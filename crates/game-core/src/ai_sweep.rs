//! The goal sweep's order (rev/ai.md "The goal sweep's order" [exe]): construction first, then ten goals in a
//! rotating order, then bringing new people back last. Every goal asked counts one call; after each sweep one bubble
//! pass moves a goal ahead of the one before it when it was asked strictly less often, so the least asked drift
//! first.

/// The rotating goals, in the original's first order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Goal {
    GetWildmen,
    Train,
    BuildVehicle,
    HouseAPerson,
    /// Task 17, not implemented: always declines.
    FetchLostPeople,
    FetchLostVehicle,
    FetchFarVehicle,
    /// Task 13, not implemented: always declines.
    Sabotage,
    PopulateDrumTower,
    FetchWood,
}

/// A tribe's rotating goals and how often each was asked.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Goals(pub Vec<(Goal, u32)>);

impl Default for Goals {
    fn default() -> Self {
        use Goal::*;
        Goals(
            [
                GetWildmen,
                Train,
                BuildVehicle,
                HouseAPerson,
                FetchLostPeople,
                FetchLostVehicle,
                FetchFarVehicle,
                Sabotage,
                PopulateDrumTower,
                FetchWood,
            ]
            .map(|g| (g, 0))
            .to_vec(),
        )
    }
}

impl Goals {
    /// The goals in the order this sweep asks them.
    pub fn order(&self) -> Vec<Goal> {
        self.0.iter().map(|g| g.0).collect()
    }

    /// `goal` was asked once more.
    pub fn asked(&mut self, goal: Goal) {
        if let Some(g) = self.0.iter_mut().find(|g| g.0 == goal) {
            g.1 += 1;
        }
    }

    /// The end of a sweep: one bubble pass, a goal swapping with the one before it when asked strictly less often.
    pub fn bubble(&mut self) {
        for k in 1..self.0.len() {
            if self.0[k].1 < self.0[k - 1].1 {
                self.0.swap(k, k - 1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_goals_asked_least_drift_ahead_one_pass_a_sweep() {
        let mut g = Goals::default();
        assert_eq!(g.order()[0], Goal::GetWildmen);
        g.asked(Goal::GetWildmen);
        g.asked(Goal::Train);
        g.bubble();
        assert_eq!(
            &g.order()[..3],
            &[Goal::GetWildmen, Goal::BuildVehicle, Goal::HouseAPerson],
            "the never asked each move up one place"
        );
        assert_eq!(
            g.order()[9],
            Goal::Train,
            "one asked sinks past all the never asked"
        );
        g.bubble();
        assert_eq!(
            &g.order()[..3],
            &[
                Goal::BuildVehicle,
                Goal::HouseAPerson,
                Goal::FetchLostPeople
            ]
        );
    }
}
