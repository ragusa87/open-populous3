//! The shot every spell cast by a shaman flies as before it takes effect (rev/spells.md "From cast to effect"): it
//! leaves her `CAST_RELEASE` into her cast, flies straight at the target (following a targeted person for the spells
//! that do, `Spell::follows`) and there the spell takes effect (`GameMap::take_effect`), unless someone shielded of another
//! tribe than the caster's, allied or not, stands on the target cell: burn, blast, lightning, whirlwind and insect shots
//! (`Spell::deflected`) then fly on to a random point `DEFLECTED` away, still the caster's.
//!
//! A spell with no shaman behind it (a trigger's or a stone head's gift, `worship::Reward::Cast`) has no shot.

use crate::angle::{Angle, TURN};
use crate::spell::Spell;
use crate::terrain::DirtyRect;
use crate::tribes::TribeId;
use crate::unit::{UnitId, isqrt, torus_delta};
use pop3_format::WORLD_UNITS_PER_CELL;

pub type SpellShotId = crate::id::Id<SpellShot>;

/// World units a turn: Blast's fireball, and the standard shot of every other spell.
pub const FIREBALL_SPEED: i32 = 1000;
pub const STANDARD_SPEED: i32 = 1400;
/// How far above the shaman's feet it leaves her.
pub const LAUNCH_HEIGHT: i32 = 0x60;
/// How far away a shield sends it: 8 cells.
pub const DEFLECTED: i32 = 8 * WORLD_UNITS_PER_CELL as i32;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SpellShot {
    /// Its caster's tribe, deflected or not.
    pub owner: TribeId,
    /// What takes effect where it lands.
    pub spell: Spell,
    /// Where it is now: world units and height.
    pub at: (u16, u16),
    pub height: i32,
    /// Where it set off from, the shaman or the shield that sent it away: world units and height.
    #[serde(default)]
    pub from: (u16, u16, i32),
    /// Where it lands: world units and the ground height there.
    pub aim: (u16, u16, i32),
    /// The person it follows.
    pub follows: Option<UnitId>,
}

impl SpellShot {
    /// World units it flies a turn.
    pub fn speed(&self) -> i32 {
        match self.spell {
            Spell::Blast { .. } => FIREBALL_SPEED,
            _ => STANDARD_SPEED,
        }
    }
}

impl Spell {
    /// Whether a shield on the target cell sends its shot away.
    pub fn deflected(&self) -> bool {
        matches!(
            self,
            Spell::Blast { .. }
                | Spell::Lightning { .. }
                | Spell::Whirlwind { .. }
                | Spell::Swarm { .. }
        )
    }

    /// Whether its shot follows the person it was cast on. Traced for the Ghost Army only; the others are a guess:
    /// every spell that does something to people, none that shapes the ground (docs/todo/spells.md "Casting").
    pub fn follows(&self) -> bool {
        matches!(
            self,
            Spell::GhostArmy { .. }
                | Spell::Blast { .. }
                | Spell::Lightning { .. }
                | Spell::Whirlwind { .. }
                | Spell::Swarm { .. }
                | Spell::Convert { .. }
                | Spell::Hypnotism { .. }
                | Spell::MagicalShield { .. }
                | Spell::Bloodlust { .. }
                | Spell::Invisibility { .. }
        )
    }
}

/// The step a shot at `at`/`h` makes towards `aim` at `speed`: its next place, and whether it got there.
pub fn fly(at: (u16, u16), h: i32, aim: (u16, u16, i32), speed: i32) -> ((u16, u16), i32, bool) {
    let (dx, dz, dy) = (
        torus_delta(at.0, aim.0),
        torus_delta(at.1, aim.1),
        aim.2 - h,
    );
    let d2 = (dx as i64).pow(2) + (dz as i64).pow(2) + (dy as i64).pow(2);
    if d2 <= (speed as i64).pow(2) {
        return ((aim.0, aim.1), aim.2, true);
    }
    let d = isqrt(d2.min(u32::MAX as i64) as u32).max(1) as i32;
    let step = |v: i32| v * speed / d;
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
    /// The person a cast of `spell` is on: the one its command carries (the hovered person, rev/spells.md "When a
    /// click is on a person" [exe]: no distance rule), if its shot follows one and that person is still out in the
    /// open.
    pub(crate) fn cast_on(&self, spell: &Spell, on: Option<UnitId>) -> Option<UnitId> {
        on.filter(|_| spell.follows()).filter(|&id| {
            self.unit(id)
                .is_some_and(|u| u.is_alive() && u.inside.is_none())
        })
    }

    /// A living person out in the open standing exactly at `at`, the lowest id: whom a computer's cast aimed at a
    /// person's place is on.
    pub(crate) fn person_at(&self, at: (u16, u16)) -> Option<UnitId> {
        self.units
            .iter()
            .filter(|u| u.is_alive() && u.inside.is_none() && (u.x, u.z) == at)
            .map(|u| u.id)
            .min_by_key(|id| id.raw())
    }

    /// `spell` leaves `player`'s shaman, counted as cast (`CastCount`), as a shot; without a living shaman it takes
    /// effect at once.
    pub(crate) fn launch(
        &mut self,
        player: TribeId,
        spell: Spell,
        follows: Option<UnitId>,
    ) -> Option<DirtyRect> {
        let from = self
            .shaman_of(player)
            .map(|u| ((u.x, u.z), self.altitude(u) as i32 + LAUNCH_HEIGHT));
        let (Some((at, height)), Some(to)) = (from, self.spell_target(&spell)) else {
            return self.release(player, spell);
        };
        if let Some(kind) = spell.kind() {
            self.count_cast(player, kind);
        }
        self.alert_spell(player, &spell);
        let aim = self.on_the_ground(to);
        let id = self.new_id_of();
        self.spell_shots.insert(
            id,
            SpellShot {
                owner: player,
                spell,
                at,
                height,
                from: (at.0, at.1, height),
                aim,
                follows,
            },
        );
        None
    }

    fn on_the_ground(&self, (x, z): (u16, u16)) -> (u16, u16, i32) {
        let ground = self
            .terrain
            .height_at(x as u32, z as u32, WORLD_UNITS_PER_CELL);
        (x, z, ground)
    }

    /// Every spell shot flies a turn towards its target; those arriving are deflected or take effect and are gone.
    pub(crate) fn tend_spell_shots(&mut self) -> Vec<DirtyRect> {
        let mut dirty = Vec::new();
        let ids: Vec<SpellShotId> = self.spell_shots.ids().collect();
        for id in ids {
            let Some(mut shot) = self.spell_shots.get(id).cloned() else {
                continue;
            };
            match shot
                .follows
                .and_then(|u| self.unit(u))
                .filter(|u| u.is_alive())
            {
                Some(u) => shot.aim = (u.x, u.z, self.altitude(u) as i32),
                None => shot.follows = None,
            }
            let there;
            (shot.at, shot.height, there) = fly(shot.at, shot.height, shot.aim, shot.speed());
            if there && self.deflects(&shot) {
                let heading = Angle::new(self.rng.next_u32() % TURN);
                let (dx, dz) = crate::steer::step(heading, DEFLECTED);
                shot.from = (shot.at.0, shot.at.1, shot.height);
                shot.follows = None;
                shot.aim = self.on_the_ground((
                    shot.at.0.wrapping_add(dx as u16),
                    shot.at.1.wrapping_add(dz as u16),
                ));
            } else if there {
                self.spell_shots.retain(|other, _| other != id);
                let spell = shot.spell.moved_to(shot.at);
                dirty.extend(self.take_effect(shot.owner, spell, Some(&shot)));
                continue;
            }
            if let Some(s) = self.spell_shots.get_mut(id) {
                *s = shot;
            }
        }
        dirty
    }

    /// Whether someone shielded, of another tribe than its caster's, sends `shot` away from the cell where it arrives.
    fn deflects(&self, shot: &SpellShot) -> bool {
        let cell = |x: u16, z: u16| (x / 512, z / 512);
        shot.spell.deflected()
            && self.units.iter().any(|u| {
                u.is_alive()
                    && u.statuses.shield.is_on()
                    && u.inside.is_none()
                    && cell(u.x, u.z) == cell(shot.at.0, shot.at.1)
                    && u.owner.tribe().is_some_and(|t| t != shot.owner)
            })
    }
}

#[cfg(test)]
impl crate::map::GameMap {
    /// Runs the shaman's cast just ordered until its shot has landed.
    pub(crate) fn run_cast(&mut self) {
        self.run(crate::unit::CAST_RELEASE);
        while !self.spell_shots.is_empty() {
            self.tick();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effect::EffectKind;
    use crate::map::GameMap;
    use crate::status::{SHIELD_STEPS, Timed};
    use crate::time::Ticks;
    use crate::unit::UnitKind;

    fn shot(spell: Spell, at: (u16, u16), aim: (u16, u16)) -> SpellShot {
        SpellShot {
            owner: TribeId::Blue,
            spell,
            at,
            height: 0,
            from: (at.0, at.1, 0),
            aim: (aim.0, aim.1, 0),
            follows: None,
        }
    }

    /// The sandbox with one shot added, and where the player's shaman stands.
    fn with(make: impl Fn((u16, u16)) -> SpellShot) -> (GameMap, SpellShotId, (u16, u16)) {
        let mut map = GameMap::sandbox_walk();
        let s = map.shaman_of(TribeId::Blue).unwrap();
        let here = (s.x, s.z);
        let id = map.new_id_of();
        map.spell_shots.insert(id, make(here));
        (map, id, here)
    }

    #[test]
    fn a_landed_blast_spawns_the_blast_and_the_explosion_together_and_no_fire_on_bare_ground() {
        let (mut map, ..) = with(|here| {
            let at = (here.0.wrapping_add(300), here.1);
            shot(Spell::Blast { at }, here, at)
        });
        map.tick();
        let has = |f: fn(&EffectKind) -> bool| map.effects.iter().any(|(_, e)| f(&e.kind));
        assert!(has(|k| matches!(k, EffectKind::SimpleBlast(_))));
        assert!(has(|k| matches!(k, EffectKind::Explosion)));
        assert!(
            !has(|k| matches!(k, EffectKind::GroundFire)),
            "bare ground: nothing to burn"
        );
        assert!(map.spell_shots.is_empty());
    }

    #[test]
    fn a_swamp_flies_1400_a_turn_before_it_is_there() {
        let mut map = GameMap::sandbox_walk();
        let s = map.shaman_of(TribeId::Blue).unwrap();
        let at = (s.x.wrapping_add(1500), s.z);
        map.launch(TribeId::Blue, Spell::Swamp { at }, None);
        let count = |m: &GameMap| (m.spell_shots.len(), m.effects.len());
        assert_eq!(count(&map), (1, 0), "it leaves her");
        map.tick();
        assert_eq!(count(&map), (1, 0), "on its way");
        map.tick();
        assert_eq!(count(&map), (0, 1), "two turns for 1500");
    }

    #[test]
    fn a_shot_follows_the_person_it_was_cast_on() {
        let mut map = GameMap::sandbox_walk();
        let s = map.shaman_of(TribeId::Blue).unwrap();
        let at = (s.x.wrapping_add(1500), s.z);
        let foe = map.spawn(TribeId::Red, UnitKind::Brave, at).id;
        let far = (at.0.wrapping_add(3000), at.1);
        assert_eq!(
            map.cast_on(&Spell::Lightning { at: far }, Some(foe)),
            Some(foe),
            "the person the command carries, however far its point"
        );
        assert_eq!(
            map.cast_on(&Spell::Swamp { at }, Some(foe)),
            None,
            "the ground"
        );
        assert_eq!(
            map.cast_on(&Spell::Lightning { at }, None),
            None,
            "no distance rule"
        );
        assert_eq!(map.person_at(at), Some(foe));
        map.launch(TribeId::Blue, Spell::GhostArmy { at }, Some(foe));
        let to = (at.0, at.1.wrapping_add(400));
        let u = map.unit_mut(foe).unwrap();
        (u.x, u.z) = to;
        map.run(Ticks::new(2));
        let landed = map.effects.iter().next().expect("landed").1;
        assert_eq!((landed.x, landed.z), to, "where the person is now");
    }

    #[test]
    fn a_shield_sends_an_enemys_blast_8_cells_away_still_its_casters() {
        let (mut map, id, here) = with(|here| {
            let at = (here.0.wrapping_add(2048), here.1);
            shot(Spell::Blast { at }, at, at)
        });
        let at = (here.0.wrapping_add(2048), here.1);
        let foe = map.spawn(TribeId::Red, UnitKind::Brave, at).id;
        map.unit_mut(foe).unwrap().statuses.shield = Timed::steps(SHIELD_STEPS);
        map.tick();
        let s = map.spell_shots.get(id).expect("deflected");
        assert_eq!(s.owner, TribeId::Blue);
        let (dx, dz) = (torus_delta(at.0, s.aim.0), torus_delta(at.1, s.aim.1));
        let away = isqrt((dx * dx + dz * dz) as u32) as i32;
        assert!((DEFLECTED - 4..=DEFLECTED).contains(&away), "{away}");
        assert!(map.effects.is_empty(), "nothing went off here");
        while !map.spell_shots.is_empty() {
            map.tick();
        }
        let blast = map
            .effects
            .iter()
            .find(|(_, e)| matches!(e.kind, EffectKind::SimpleBlast(_)))
            .expect("landed over there")
            .1;
        assert_eq!(blast.owner.tribe(), Some(TribeId::Blue));
    }

    #[test]
    fn an_allys_shield_deflects_too() {
        let (mut map, id, here) = with(|here| shot(Spell::Blast { at: here }, here, here));
        map.tribes = map.tribes.clone().with_allies([0b1111; 4]);
        assert!(map.tribes.allied(TribeId::Red, TribeId::Blue));
        let ally = map.spawn(TribeId::Red, UnitKind::Brave, here).id;
        map.unit_mut(ally).unwrap().statuses.shield = Timed::steps(SHIELD_STEPS);
        map.tick();
        assert!(map.spell_shots.get(id).is_some());
    }

    #[test]
    fn a_shield_lets_its_own_tribes_shots_and_the_other_spells_through() {
        for (spell, owner) in [
            (Spell::Blast { at: (0, 0) }, TribeId::Red),
            (Spell::Swamp { at: (0, 0) }, TribeId::Blue),
        ] {
            let (mut map, id, here) = with(|here| SpellShot {
                owner,
                ..shot(spell, here, here)
            });
            let ally = map.spawn(TribeId::Red, UnitKind::Brave, here).id;
            map.unit_mut(ally).unwrap().statuses.shield = Timed::steps(SHIELD_STEPS);
            map.tick();
            assert!(map.spell_shots.get(id).is_none(), "{spell:?} landed");
        }
    }

    #[test]
    fn a_strike_knows_where_its_shot_came_from() {
        let (mut map, _, here) = with(|here| {
            let at = (here.0.wrapping_add(2000), here.1);
            shot(Spell::Lightning { at }, here, at)
        });
        while !map.spell_shots.is_empty() {
            map.tick();
        }
        let from = map.effects.entries().find_map(|(_, e)| match &e.kind {
            EffectKind::Lightning(strike) => Some((strike.from, strike.bolt)),
            _ => None,
        });
        let short = crate::lightning::short_of((here.0.wrapping_add(2000), here.1), here);
        assert_eq!(from, Some((Some((here.0, here.1, 0)), Some(short))));
    }
}
