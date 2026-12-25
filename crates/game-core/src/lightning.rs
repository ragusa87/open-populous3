//! Lightning (rev/spell-effects.md "Per spell" 3, "Components" Lightning 7/0x1E, rev/fire.md "Lightning, from cast to
//! corpse"), an effect (`effect::EffectKind::Lightning`): on its first turn it strikes up to `KILLS` people in the
//! target cell, whatever their health and tribe (own followers and enemy shamans too) but the caster's own shaman and
//! the shielded and angels of death (`effect::hurts`): `WorldEvent::Strike`, thrown about by the blast and dead 17 turns later
//! (`Unit::strike`). It sets the building there on fire (`crate::fire`: the people inside are not struck, they come
//! out 8 turns later, panicking), burns the trees of the cell or else lights a fire (`ground_fire`), and spawns a
//! simple blast; the rest of its turns the bolt is only seen.

use crate::effect::{DamageKind, Effect, EffectKind};
use crate::event::WorldEvent;
use crate::map::GameMap;
use crate::time::{Countdown, Ticks};
use crate::tribes::Owner;
use crate::unit::{Unit, UnitId, cell_of};

/// `LIGHTNING_NUM_KILLS` (file and exe 6) + 1: the most people one strike kills.
pub const KILLS: usize = 7;
/// How long the strike is seen, its flash the longest [guess: the length of the ghost's, the same sprite's effect].
pub const STRIKE_TICKS: Ticks = Ticks::new(8);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Strike {
    /// Whether it has struck (its first turn).
    struck: bool,
    /// Where the bolt comes from, `BOLT_HEIGHT` over the ground there, only seen: short of a target on the ground
    /// (`short_of`), None straight down on a person.
    #[serde(default)]
    pub bolt: Option<(u16, u16)>,
    /// Where its shot came from (world units and height), only seen: the sparks along its way.
    #[serde(default)]
    pub from: Option<(u16, u16, i32)>,
}

/// How far short of its target, towards the caster, the bolt stands (world units), and its height over the ground.
pub const BOLT_SHORT: i32 = 1536;
pub const BOLT_HEIGHT: i32 = 1024;

/// The point `BOLT_SHORT` from `at` towards a caster at `from`, at most at the caster.
pub fn short_of(at: (u16, u16), from: (u16, u16)) -> (u16, u16) {
    let (dx, dz) = (
        crate::unit::torus_delta(at.0, from.0),
        crate::unit::torus_delta(at.1, from.1),
    );
    let d = crate::unit::isqrt((dx * dx + dz * dz) as u32).max(1) as i32;
    let part = |v: i32| (v * BOLT_SHORT.min(d) / d) as u16;
    (at.0.wrapping_add(part(dx)), at.1.wrapping_add(part(dz)))
}

/// A strike cast by tribe `owner` at `at` (world units), its bolt straight down.
pub fn effect(owner: impl Into<Owner>, at: (u16, u16)) -> Effect {
    effect_from(owner, at, None, false)
}

/// The same, brought by a shot from `from`: its bolt short of `at`, or straight down when cast on a `person`.
pub fn effect_from(
    owner: impl Into<Owner>,
    at: (u16, u16),
    from: Option<(u16, u16, i32)>,
    person: bool,
) -> Effect {
    let bolt = from
        .filter(|_| !person)
        .map(|(x, z, _)| short_of(at, (x, z)));
    Effect::new(
        owner,
        at,
        Countdown::new(STRIKE_TICKS),
        EffectKind::Lightning(Strike {
            struck: false,
            bolt,
            from,
        }),
    )
}

impl Strike {
    /// One turn of the strike at `at` cast by `owner` on `world`: on the first, the kills, the fires and the blast.
    pub fn turn(&mut self, at: (u16, u16), owner: Owner, world: &GameMap) -> Vec<WorldEvent> {
        if std::mem::replace(&mut self.struck, true) {
            return Vec::new();
        }
        let building = world
            .buildings
            .iter()
            .find(|b| b.covers(at, 0))
            .map(|b| b.id);
        let mut events: Vec<WorldEvent> = struck(at, owner, &world.units)
            .into_iter()
            .map(|unit| WorldEvent::Strike { unit, from: owner })
            .collect();
        events.extend(building.map(|building| WorldEvent::SetFire {
            building,
            by: owner,
        }));
        events.push(
            crate::ground_fire::burn_cell(at, |c| world.flammable(c)).unwrap_or_else(|| {
                WorldEvent::SpawnEffect(crate::ground_fire::lightning(owner, at))
            }),
        );
        events.push(WorldEvent::SpawnEffect(crate::blast::effect_with(
            owner,
            at,
            crate::blast::BlastConfig::TRAILING,
        )));
        events
    }
}

/// The people a strike at `at` by `owner` kills (ids): the living ones in its cell, not inside a building (the original
/// walks the cell's unit list, which a person inside is not in, rev/spell-effects.md spell 3), that it can hurt
/// (`effect::hurts`: not the caster's own shaman, not the shielded), in id order, at most `KILLS`.
pub fn struck(at: (u16, u16), owner: Owner, units: &[Unit]) -> Vec<UnitId> {
    let cell = (cell_of(at.0), cell_of(at.1));
    units
        .iter()
        .filter(|u| {
            u.in_the_open()
                && u.cell() == cell
                && crate::effect::hurts(u, DamageKind::Lightning, Some(owner))
        })
        .take(KILLS)
        .map(|u| u.id)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::Id;
    use crate::status::{SHIELD_STEPS, Timed};
    use crate::tribes::TribeId;
    use crate::unit::UnitKind;

    const AT: (u16, u16) = (10 * 512 + 256, 20 * 512 + 256);

    fn person(id: u32, owner: Owner, kind: UnitKind, at: (u16, u16)) -> Unit {
        Unit::new(Id::from_raw(id), owner, kind, at)
    }

    #[test]
    fn kills_at_most_seven_in_its_cell_of_any_tribe() {
        let mut units: Vec<Unit> = (1..=9)
            .map(|id| {
                person(
                    id,
                    if id % 2 == 0 {
                        Owner::Tribe(TribeId::Red)
                    } else {
                        Owner::Tribe(TribeId::Blue)
                    },
                    UnitKind::Brave,
                    (AT.0 + id as u16 * 20, AT.1),
                )
            })
            .collect();
        units.push(person(
            10,
            Owner::Tribe(TribeId::Red),
            UnitKind::Brave,
            (AT.0 + 512, AT.1),
        ));
        assert_eq!(
            struck(AT, Owner::Tribe(TribeId::Blue), &units),
            [1, 2, 3, 4, 5, 6, 7].map(Id::from_raw),
            "own braves too, 7 at most, in id order"
        );
        assert!(
            !struck(AT, Owner::Tribe(TribeId::Blue), &units).contains(&Id::from_raw(10)),
            "the next cell is spared"
        );
    }

    #[test]
    fn spares_the_casters_shaman_and_the_shielded_not_an_enemy_shaman() {
        let mut shielded = person(3, Owner::Tribe(TribeId::Red), UnitKind::Warrior, AT);
        shielded.statuses.shield = Timed::steps(SHIELD_STEPS);
        let units = [
            person(1, Owner::Tribe(TribeId::Blue), UnitKind::Shaman, AT),
            person(2, Owner::Tribe(TribeId::Red), UnitKind::Shaman, AT),
            shielded,
        ];
        assert_eq!(
            struck(AT, Owner::Tribe(TribeId::Blue), &units),
            [Id::from_raw(2)]
        );
    }

    #[test]
    fn spares_every_angel_of_death() {
        let units = [
            person(1, Owner::Tribe(TribeId::Red), UnitKind::AngelOfDeath, AT),
            person(2, Owner::Tribe(TribeId::Blue), UnitKind::AngelOfDeath, AT),
            person(3, Owner::Tribe(TribeId::Red), UnitKind::Brave, AT),
        ];
        assert_eq!(
            struck(AT, Owner::Tribe(TribeId::Blue), &units),
            [Id::from_raw(3)]
        );
    }

    #[test]
    fn does_not_spare_a_ghost_shaman_of_the_casters_own_tribe() {
        let mut ghost = person(1, Owner::Tribe(TribeId::Blue), UnitKind::Shaman, AT);
        ghost.statuses.ghost = true;
        let units = [ghost];
        assert_eq!(
            struck(AT, Owner::Tribe(TribeId::Blue), &units),
            [Id::from_raw(1)],
            "has no real body: the usual spare-the-caster's-shaman reason doesn't apply (docs/plans/ghost.md)"
        );
    }

    #[test]
    fn spares_the_people_inside_a_building() {
        let mut inside = person(1, Owner::Tribe(TribeId::Red), UnitKind::Brave, AT);
        inside.inside = Some(crate::unit::Inside {
            building: Id::from_raw(50),
            door: AT,
        });
        let units = [
            inside,
            person(2, Owner::Tribe(TribeId::Red), UnitKind::Brave, AT),
        ];
        assert_eq!(
            struck(AT, Owner::Tribe(TribeId::Blue), &units),
            [Id::from_raw(2)]
        );
    }

    fn world(
        units: Vec<Unit>,
        buildings: Vec<crate::building::Building>,
        trees: Vec<crate::tree::Tree>,
    ) -> GameMap {
        let mut map = GameMap::bare("strike", crate::terrain::Heightmap::new(128), Vec::new());
        (map.units, map.buildings, map.trees) = (units, buildings, trees);
        map
    }

    fn kinds(events: &[WorldEvent]) -> Vec<String> {
        events
            .iter()
            .map(|e| match e {
                WorldEvent::SpawnEffect(e) => format!("{:?}", std::mem::discriminant(&e.kind)),
                e => format!("{e:?}"),
            })
            .collect()
    }

    #[test]
    fn sets_the_building_it_hits_on_fire_and_lights_a_fire_on_bare_ground() {
        let hut = crate::building::Building {
            id: Id::from_raw(50),
            ..crate::building::Building::new(
                crate::building::BuildingKind::Hut { size: 1 },
                TribeId::Blue,
                AT.0 - 256,
                AT.1 - 256,
                0,
            )
        };
        let events = Strike::default().turn(
            AT,
            Owner::Tribe(TribeId::Blue),
            &world(vec![], vec![hut], vec![]),
        );
        assert_eq!(
            events[0],
            WorldEvent::SetFire {
                building: Id::from_raw(50),
                by: Owner::Tribe(TribeId::Blue)
            }
        );
        let fire = crate::ground_fire::lightning(TribeId::Blue, AT);
        assert_eq!(events[1], WorldEvent::SpawnEffect(fire), "no tree: a fire");
    }

    #[test]
    fn burns_the_tree_of_its_cell_instead_of_lighting_a_fire() {
        let tree = crate::tree::Tree::new((10, 20), 0, 2);
        let events = Strike::default().turn(
            AT,
            Owner::Tribe(TribeId::Blue),
            &world(vec![], vec![], vec![tree.clone()]),
        );
        assert_eq!(events[0], WorldEvent::BurnCell { cell: (10, 20) });
        let bare = crate::tree::Tree::new((10, 20), 0, 0);
        assert_eq!(
            kinds(&Strike::default().turn(
                AT,
                Owner::Tribe(TribeId::Blue),
                &world(vec![], vec![], vec![bare])
            )),
            kinds(&[
                WorldEvent::SpawnEffect(crate::ground_fire::lightning(TribeId::Blue, AT)),
                WorldEvent::SpawnEffect(crate::blast::effect_with(
                    TribeId::Blue,
                    AT,
                    crate::blast::BlastConfig::TRAILING
                ))
            ]),
            "nothing to burn"
        );
    }

    #[test]
    fn strikes_once_then_only_shows() {
        let map = world(
            vec![person(1, Owner::Tribe(TribeId::Red), UnitKind::Brave, AT)],
            vec![],
            vec![],
        );
        let mut s = Strike::default();
        let first = s.turn(AT, Owner::Tribe(TribeId::Blue), &map);
        assert!(
            matches!(first[0], WorldEvent::Strike { unit, from: Owner::Tribe(TribeId::Blue) } if unit == Id::from_raw(1))
        );
        assert!(
            matches!(first.last(), Some(WorldEvent::SpawnEffect(e)) if matches!(e.kind, EffectKind::SimpleBlast(_))),
            "and a simple blast"
        );
        assert!(s.turn(AT, Owner::Tribe(TribeId::Blue), &map).is_empty());
    }

    #[test]
    fn its_victims_are_thrown_then_dead_and_counted_once() {
        let mut terrain = crate::terrain::Heightmap::new(128);
        for (x, z) in (0..128).flat_map(|z| (0..128).map(move |x| (x, z))) {
            terrain.set(x, z, 200);
        }
        let mut map = GameMap::bare("strike", terrain, Vec::new());
        let at = (AT.0 + 100, AT.1);
        let foe = map.spawn(TribeId::Red, UnitKind::Brave, at).id;
        map.add_effect(effect(TribeId::Blue, AT));
        map.tick();
        let mut thrown = false;
        for _ in 0..crate::unit::STRUCK_TICKS.get() - 2 {
            map.tick();
            let u = map.unit(foe).expect("still there");
            assert!(u.is_alive());
            thrown |= u.motion.airborne();
        }
        assert!(thrown, "the strike's own blast throws it");
        for _ in 0..3 {
            map.tick();
        }
        assert!(map.unit(foe).is_none_or(|u| !u.is_alive()));
        assert_eq!(
            map.kills[TribeId::Blue.as_usize()][TribeId::Red.as_usize()],
            1
        );
    }

    #[test]
    fn the_bolt_stands_3_cells_short_towards_the_caster() {
        assert_eq!(short_of(AT, (AT.0 + 4000, AT.1)), (AT.0 + 1536, AT.1));
        assert_eq!(
            short_of(AT, (AT.0, AT.1 - 900)),
            (AT.0, AT.1 - 900),
            "never past them"
        );
    }
}
