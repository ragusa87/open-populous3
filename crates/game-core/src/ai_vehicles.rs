//! A computer tribe's vehicles (ai-scripts.md "States" `BUILD_VEHICLE`, "Attacks and spells" `ATTACK_BY_BOAT`).
//! `STATE_BUILD_VEHICLE`: "braves build boats or balloons at their huts" [wiki], no rule traced. [guess: ours crews each
//! own finished vehicle hut with idle braves on every sweep while the tribe has fewer than `PER_HUT` vehicles of its
//! kind for each such hut, and sends the crew out once it has them, or with the state off]

use crate::ai::state;
use crate::building::{BuildingId, Stage};
use crate::command::Command;
use crate::map::{GameMap, torus_dist2};
use crate::time::Every;
use crate::tribes::{Owner, TribeId};
use crate::unit::{Action, Order, UnitKind};
use crate::vehicle::VehicleKind;

/// How often a tribe looks at its vehicle huts [guess: the native sweep's period].
pub const VEHICLE_EVERY: Every = Every::new(64);
/// Vehicles a tribe keeps for each of its huts of their kind [guess].
pub const PER_HUT: usize = 2;

impl GameMap {
    /// `owner`'s vehicles of `kind`, not destroyed.
    pub(crate) fn ai_vehicles_of(&self, owner: TribeId, kind: VehicleKind) -> usize {
        self.vehicles
            .iter()
            .filter(|(_, v)| v.kind == kind && v.owner == Owner::Tribe(owner) && !v.is_destroyed())
            .count()
    }

    fn ai_release_crew(&mut self, hut: BuildingId) {
        let Some(door) = self.building(hut).map(|b| b.door()) else {
            return;
        };
        self.send_out(hut, door, |u| u.work == Some(hut));
        for u in self.units.iter_mut().filter(|u| u.work == Some(hut)) {
            u.work = None;
        }
    }

    pub(crate) fn tend_ai_vehicle_huts(&mut self) {
        let owners: Vec<TribeId> = self.ai.iter().map(|a| a.owner).collect();
        for owner in owners {
            if !VEHICLE_EVERY.fires(
                self.now,
                owner.as_u8() as u32 + 3 * VEHICLE_EVERY.period() / 4,
            ) {
                continue;
            }
            let on = self.ai_state(owner, state::BUILD_VEHICLE);
            let huts: Vec<(BuildingId, (u16, u16), VehicleKind)> = self
                .buildings
                .iter()
                .filter(|b| b.owner == owner && b.stage() == Stage::Built)
                .filter_map(|b| VehicleKind::made_by(b.kind).map(|k| (b.id, (b.x, b.z), k)))
                .collect();
            for &(hut, site, kind) in &huts {
                let of_kind = huts.iter().filter(|h| h.2 == kind).count();
                let crew = self.workers(hut).count();
                if !on || self.ai_vehicles_of(owner, kind) >= of_kind * PER_HUT {
                    if crew > 0 {
                        self.ai_release_crew(hut);
                    }
                    continue;
                }
                let wanted = (kind.crew() as usize).saturating_sub(crew);
                let mut braves: Vec<_> = self
                    .units
                    .iter()
                    .filter(|u| {
                        u.owner == owner
                            && u.kind == UnitKind::Brave
                            && matches!(u.action, Action::Idle)
                            && u.is_free()
                            && u.in_the_open()
                            && u.work.is_none()
                            && u.aboard.is_none()
                            && u.queued_patrol().is_empty()
                    })
                    .map(|u| (torus_dist2(site, (u.x, u.z)), u.id))
                    .collect();
                braves.sort();
                for (_, unit) in braves.into_iter().take(wanted) {
                    self.apply(&Command::OrderUnit {
                        player: owner,
                        unit,
                        order: Order::Enter { site },
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::NativeAi;
    use crate::building::{Building, BuildingKind};
    use crate::site::ReincarnationSite;
    use crate::terrain::Heightmap;
    use crate::time::Ticks;
    use crate::vehicle::Vehicle;

    fn map() -> (GameMap, BuildingId) {
        let mut terrain = Heightmap::new(64);
        for z in 0..64 {
            for x in 0..64 {
                terrain.set(x, z, if x < 30 { 100 } else { 0 });
            }
        }
        let sites = vec![ReincarnationSite::at_cell(TribeId::Red, (15, 20), 100)];
        let mut map = GameMap::bare("t", terrain, sites);
        map.ai.push(NativeAi::new(TribeId::Red));
        let hut = map.add_building(Building::new(
            BuildingKind::BoatHut,
            TribeId::Red,
            26 * 512 + 256,
            20 * 512 + 256,
            0,
        ));
        for i in 0..6 {
            map.spawn(TribeId::Red, UnitKind::Brave, (18 * 512, (16 + i) * 512));
        }
        (map, hut)
    }

    #[test]
    fn with_the_state_on_idle_braves_crew_the_boat_hut_up_to_its_crew() {
        let (mut map, hut) = map();
        map.run(Ticks::new(70));
        assert_eq!(map.workers(hut).count(), 0, "off by default");
        map.ai_set_state(TribeId::Red, state::BUILD_VEHICLE, true);
        map.run(Ticks::new(70));
        assert_eq!(map.workers(hut).count(), VehicleKind::Boat.crew() as usize);
    }

    #[test]
    fn the_crew_is_sent_out_once_the_tribe_has_its_boats() {
        let (mut map, hut) = map();
        map.ai_set_state(TribeId::Red, state::BUILD_VEHICLE, true);
        map.run(Ticks::new(70));
        assert!(map.workers(hut).count() > 0);
        for z in [10, 30] {
            map.add_vehicle(Vehicle::new(
                VehicleKind::Boat,
                Owner::Tribe(TribeId::Red),
                (40 * 512, z * 512),
                crate::angle::Angle::ZERO,
            ));
        }
        map.run(Ticks::new(70));
        assert_eq!(map.workers(hut).count(), 0);
    }
}
