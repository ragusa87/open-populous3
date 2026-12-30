//! What someone is about, told as the original's kinds of order (rev/ui.md "Right-click query"): the order being
//! carried out, then those waiting (`GameMap::errands`). Read for the client's right-click query only.

use crate::map::GameMap;
use crate::patrol::PatrolAction;
use crate::unit::{Order, Unit};
use crate::vehicle::VehicleId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Errand {
    Move,
    Attack,
    Enter,
    /// Cutting or picking up wood.
    Gather,
    Arson,
    /// At work on a building.
    Work,
    Board(VehicleId),
    /// Praying at a vault or a totem.
    Pray,
    Disguise,
    /// Going round a guard post, or guarding the shaman.
    Guard,
}

impl Errand {
    /// The kind of `order`, None for one that is nothing to do (stop, a cast).
    pub fn of(order: &Order) -> Option<Errand> {
        Some(match order {
            Order::MoveTo { .. } | Order::GetOff => Errand::Move,
            Order::Campfire { .. } | Order::Guard => Errand::Guard,
            Order::CutTree { .. } | Order::FetchWood | Order::PickUp { .. } => Errand::Gather,
            Order::Build { .. } => Errand::Work,
            Order::Enter { .. } => Errand::Enter,
            Order::Worship { .. } => Errand::Pray,
            Order::Attack { .. } => Errand::Attack,
            Order::Board { vehicle } => Errand::Board(*vehicle),
            Order::Arson { .. } | Order::BurnTree { .. } => Errand::Arson,
            Order::Disguise { .. } => Errand::Disguise,
            Order::Cast | Order::Stop => return None,
        })
    }
}

impl GameMap {
    /// What `u` is doing on orders, then what waits: its chained orders, then the rest of its patrol's points.
    pub fn errands(&self, u: &Unit) -> Vec<Errand> {
        let points = u.queued_patrol().iter().skip(1);
        let patrol = points.filter_map(|p| {
            Some(match self.patrol_points.get(p)?.action {
                PatrolAction::GoTo(_) => Errand::Move,
                PatrolAction::Ring { .. } => Errand::Guard,
                PatrolAction::Attack(_) => Errand::Attack,
            })
        });
        u.errand()
            .into_iter()
            .chain(u.queued().iter().filter_map(Errand::of))
            .chain(patrol)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Command;
    use crate::tribes::TribeId;
    use crate::unit::UnitKind;

    #[test]
    fn the_order_under_way_comes_first_then_those_waiting() {
        let mut m = GameMap::sandbox_walk();
        let c = m.terrain.size() as i32 / 2;
        let at = |dx| crate::slots::cell_centre((c + dx, c));
        let id = m.spawn(TribeId::Blue, UnitKind::Brave, at(0)).id;
        let told = |m: &GameMap| m.errands(m.unit(id).unwrap());
        assert_eq!(told(&m), []);
        let (player, units) = (TribeId::Blue, vec![id]);
        m.apply(&Command::SetPatrol {
            player,
            units: units.clone(),
            at: at(4),
        });
        assert_eq!(told(&m), [Errand::Move]);
        for dx in [6, 8] {
            m.apply(&Command::AddPatrolPoint {
                player,
                units: units.clone(),
                at: at(dx),
            });
        }
        assert_eq!(told(&m), [Errand::Move; 3]);
        m.apply(&Command::OrderUnit {
            player,
            unit: id,
            order: Order::FetchWood,
        });
        assert_eq!(told(&m).len(), 1, "a direct order drops the patrol");
    }
}
