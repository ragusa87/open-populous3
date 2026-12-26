//! A computer tribe's marker guards (ai-scripts.md "Markers, guards and the base", rev/ai.md "PopScript's
//! marker/guard commands, confirmed as task 24", rev/orders.md "Formations, guard posts and sidestepping" [exe]):
//! `SET_MARKER_ENTRY` fills one of 4 slots, `MARKER_ENTRIES` queues their groups, `GUARD_AT_MARKER` and
//! `GUARD_BETWEEN_MARKERS` queue one directly, and the groups are gathered and sent one after another. A sent
//! group holds its first marker: a guard ring never reports done, so the second is reached only once the first
//! marker's cell can no longer be guarded. Losses are not replaced. `CLEAR_GUARDING_FROM` gives whoever guards a slot's markers a move to
//! where it stands, which drops the guard, a standing one's claim too [guess: what ends it is not traced]. Reaches the simulation only through commands, like the rest of `ai.rs`.

use crate::command::Command;
use crate::map::GameMap;
use crate::tribes::TribeId;
use crate::unit::{Action, Order, UnitId, UnitKind};
use std::collections::VecDeque;

/// `SET_MARKER_ENTRY`'s slots [exe].
pub const ENTRIES: usize = 4;
/// Each troop count is clamped to this [exe].
pub const MAX_TROOPS: i32 = 100;
/// The troops of a group, in the scripts' order: braves, warriors, firewarriors, preachers.
pub const TROOP_KINDS: [UnitKind; 4] = [
    UnitKind::Brave,
    UnitKind::Warrior,
    UnitKind::Firewarrior,
    UnitKind::Preacher,
];

/// A group to put up: its markers (the second `None` for one marker), how many of each troop kind, and whether
/// it only stands at the marker (`ONLY_STAND_AT_MARKERS`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GuardGroup {
    pub m1: i32,
    pub m2: Option<i32>,
    pub troops: [u8; 4],
    pub stand: bool,
}

impl GuardGroup {
    /// A group from a script's arguments: a negative second marker is none, counts clamped to 0-100.
    pub fn new(m1: i32, m2: i32, troops: [i32; 4]) -> Self {
        GuardGroup {
            m1,
            m2: (m2 >= 0).then_some(m2),
            troops: troops.map(|n| n.clamp(0, MAX_TROOPS) as u8),
            stand: false,
        }
    }
}

/// A tribe's marker guards: the 4 slots, the one-shot stand flag and the groups waiting to go, first first.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Guards {
    entries: [Option<GuardGroup>; ENTRIES],
    only_stand: bool,
    pending: VecDeque<GuardGroup>,
}

impl Guards {
    /// `SET_MARKER_ENTRY`: slot `entry` defined, nothing started.
    pub fn set_entry(&mut self, entry: i32, group: GuardGroup) {
        if let Some(slot) = usize::try_from(entry)
            .ok()
            .and_then(|e| self.entries.get_mut(e))
        {
            *slot = Some(group);
        }
    }

    /// `ONLY_STAND_AT_MARKERS`: the next `MARKER_ENTRIES` only stands.
    pub fn only_stand(&mut self) {
        self.only_stand = true;
    }

    /// `MARKER_ENTRIES`: the named, defined slots' groups queued in order; the stand flag read and cleared.
    pub fn activate(&mut self, entries: [i32; 4]) {
        let stand = std::mem::take(&mut self.only_stand);
        let groups: Vec<GuardGroup> = entries.into_iter().filter_map(|e| self.entry(e)).collect();
        for group in groups {
            self.pending.push_back(GuardGroup { stand, ..group });
        }
    }

    /// `GUARD_AT_MARKER`/`GUARD_BETWEEN_MARKERS`: one group queued, never standing.
    pub fn guard(&mut self, group: GuardGroup) {
        self.pending.push_back(GuardGroup {
            stand: false,
            ..group
        });
    }

    /// The markers of the named, defined slots (`CLEAR_GUARDING_FROM`).
    pub fn markers_of(&self, entries: [i32; 4]) -> Vec<i32> {
        entries
            .into_iter()
            .filter_map(|e| self.entry(e))
            .flat_map(|g| std::iter::once(g.m1).chain(g.m2))
            .collect()
    }

    fn entry(&self, e: i32) -> Option<GuardGroup> {
        usize::try_from(e).ok().and_then(|e| *self.entries.get(e)?)
    }

    pub fn next(&self) -> Option<GuardGroup> {
        self.pending.front().copied()
    }

    pub fn sent(&mut self) {
        self.pending.pop_front();
    }
}

impl GameMap {
    /// Each tick, each computer tribe sends its next waiting group, if it has anyone free for it.
    pub(crate) fn tend_ai_guards(&mut self) {
        for i in 0..self.ai.len() {
            let owner = self.ai[i].owner;
            let Some(group) = self.ai[i].guards.next() else {
                continue;
            };
            if self.ai_send_guards(owner, group) {
                self.ai[i].guards.sent();
            }
        }
    }

    pub(crate) fn ai_guards_mut(&mut self, owner: TribeId) -> Option<&mut Guards> {
        self.ai
            .iter_mut()
            .find(|a| a.owner == owner)
            .map(|a| &mut a.guards)
    }

    /// The group's troops, the free ones of each kind nearest its first marker, sent there: into the tribe's
    /// building on that cell or onto it when it only stands, claimed for good (`Unit::post`), else to guard it (its ring, `campfire::GuardRing`, then the second marker's
    /// should the first be lost). Whether it is done with: sent, or its marker missing; with nobody free it
    /// waits [guess: the gathering's wait is not traced].
    fn ai_send_guards(&mut self, owner: TribeId, group: GuardGroup) -> bool {
        let Some(at) = self.marker_pos(group.m1) else {
            return true;
        };
        let recruits = self.guard_recruits(owner, group.troops, at);
        if recruits.is_empty() {
            return false;
        }
        if group.stand {
            let post = (crate::unit::cell_of(at.0), crate::unit::cell_of(at.1));
            let order = self
                .buildings
                .iter()
                .find(|b| b.owner == owner && b.covers(at, 0))
                .map_or(Order::MoveTo { x: at.0, z: at.1 }, |b| Order::Enter {
                    site: (b.x, b.z),
                });
            for unit in recruits {
                self.apply(&Command::OrderUnit {
                    player: owner,
                    unit,
                    order,
                });
                if let Some(i) = self.unit_index(unit) {
                    self.units[i].set_post(Some(post));
                }
            }
        } else {
            let cells: Vec<(i32, i32)> = std::iter::once(group.m1)
                .chain(group.m2)
                .filter_map(|m| self.marker_cell(m))
                .map(|(x, z)| (x as i32, z as i32))
                .collect();
            self.guard_cells(owner, &recruits, cells);
        }
        true
    }

    /// Up to `troops` of each kind of `owner`'s free people, by the computer's worker pick round `at` (`ai_pick`).
    fn guard_recruits(&self, owner: TribeId, troops: [u8; 4], at: (u16, u16)) -> Vec<UnitId> {
        let mut recruits = Vec::new();
        for (kind, n) in TROOP_KINDS.into_iter().zip(troops) {
            recruits.extend(
                self.ai_pick(at, n as usize, crate::ai_pick::Skip::default(), |u| {
                    u.owner == owner
                        && u.kind == kind
                        && !u.statuses.ghost
                        && u.is_free()
                        && u.work.is_none()
                        && u.aboard.is_none()
                        && u.queued_patrol().is_empty()
                        && !matches!(u.action, Action::Attacking { .. })
                }),
            );
        }
        recruits
    }

    /// `CLEAR_GUARDING_FROM`: every person of `owner` guarding one of the named slots' marker cells gets a move to
    /// where it stands.
    pub(crate) fn ai_clear_guarding(&mut self, owner: TribeId, entries: [i32; 4]) {
        let Some(markers) = self.ai_guards_mut(owner).map(|g| g.markers_of(entries)) else {
            return;
        };
        let cells: Vec<(u8, u8)> = markers
            .into_iter()
            .filter_map(|m| self.marker_cell(m))
            .collect();
        let guards: Vec<(UnitId, (u16, u16))> = self
            .units
            .iter()
            .filter(|u| u.owner == owner)
            .filter(|u| {
                u.post()
                    .is_some_and(|(x, z)| cells.contains(&(x as u8, z as u8)))
                    || u.queued_patrol().front().is_some_and(|p| {
                        self.patrol_spot(p).is_some_and(|(x, z)| {
                            cells.contains(&(
                                crate::unit::cell_of(x) as u8,
                                crate::unit::cell_of(z) as u8,
                            ))
                        })
                    })
            })
            .map(|u| (u.id, (u.x, u.z)))
            .collect();
        for (unit, (x, z)) in guards {
            self.apply(&Command::OrderUnit {
                player: owner,
                unit,
                order: Order::MoveTo { x, z },
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_are_defined_then_queued_in_order_the_stand_flag_once() {
        let mut g = Guards::default();
        g.set_entry(0, GuardGroup::new(3, -1, [2, 0, 0, 0]));
        g.set_entry(2, GuardGroup::new(5, 6, [0, 300, -4, 1]));
        g.set_entry(4, GuardGroup::new(9, -1, [1, 0, 0, 0]));
        assert_eq!(g.next(), None, "nothing started");
        assert_eq!(g.entry(2).unwrap().troops, [0, 100, 0, 1], "clamped");
        g.only_stand();
        g.activate([2, 1, 0, -1]);
        assert_eq!(
            g.next().map(|x| (x.m1, x.m2, x.stand)),
            Some((5, Some(6), true))
        );
        g.sent();
        assert_eq!(
            g.next().map(|x| (x.m1, x.m2, x.stand)),
            Some((3, None, true))
        );
        g.sent();
        assert_eq!(g.next(), None, "slot 1 undefined");
        g.activate([0, -1, -1, -1]);
        assert!(!g.next().unwrap().stand, "the flag is read once");
        assert_eq!(g.markers_of([2, 0, 3, -1]), vec![5, 6, 3]);
    }
}
