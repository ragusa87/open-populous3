//! A computer tribe's marker guards (ai-scripts.md "Markers, guards and the base", rev/ai.md "PopScript's
//! marker/guard commands, confirmed as task 24", rev/orders.md "Formations, guard posts and sidestepping" [exe]):
//! `SET_MARKER_ENTRY` fills one of 4 slots, `MARKER_ENTRIES` queues their groups, `GUARD_AT_MARKER` and
//! `GUARD_BETWEEN_MARKERS` queue one directly, and the groups are gathered and sent one after another. A sent
//! group holds its first marker: a guard ring never reports done, so the second is reached only once the first
//! marker's cell can no longer be guarded. Losses are not replaced by themselves: a group activated again is topped up to
//! its counts. `CLEAR_GUARDING_FROM` gives whoever guards a slot's markers a move to
//! where it stands, which drops the guard, a standing one's claim too [guess: what ends it is not traced]. Reaches the simulation only through commands, like the rest of `ai.rs`.

use crate::command::Command;
use crate::map::GameMap;
use crate::tribes::TribeId;
use crate::unit::{Action, Order, Unit, UnitId, UnitKind};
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
    /// `GUARD_WITH_GHOSTS`: the tribe's ghosts of any kind, up to the sum of the counts.
    #[serde(default)]
    pub ghosts: bool,
}

/// `troops` less the `present` ones on guard already, whatever their kinds: braves first, then in `TROOP_KINDS`' order
/// [exe].
fn topped_up(mut troops: [u8; 4], mut present: usize) -> [u8; 4] {
    for n in &mut troops {
        let off = present.min(*n as usize);
        *n -= off as u8;
        present -= off;
    }
    troops
}

impl GuardGroup {
    /// A group from a script's arguments: a negative second marker is none, counts clamped to 0-100.
    pub fn new(m1: i32, m2: i32, troops: [i32; 4]) -> Self {
        GuardGroup {
            m1,
            m2: (m2 >= 0).then_some(m2),
            troops: troops.map(|n| n.clamp(0, MAX_TROOPS) as u8),
            stand: false,
            ghosts: false,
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

/// Free for a guard's errand.
fn can_guard(u: &Unit) -> bool {
    u.is_alive()
        && u.is_free()
        && u.work.is_none()
        && u.aboard.is_none()
        && u.queued_patrol().is_empty()
        && !matches!(u.action, Action::Attacking { .. })
}

impl GameMap {
    /// Each tick, each computer tribe sends its next waiting group.
    pub(crate) fn tend_ai_guards(&mut self) {
        for i in 0..self.ai.len() {
            let owner = self.ai[i].owner;
            let Some(group) = self.ai[i].guards.next() else {
                continue;
            };
            self.ai[i].guards.sent();
            self.ai_send_guards(owner, group);
        }
    }

    pub(crate) fn ai_guards_mut(&mut self, owner: TribeId) -> Option<&mut Guards> {
        self.ai
            .iter_mut()
            .find(|a| a.owner == owner)
            .map(|a| &mut a.guards)
    }

    /// The cells of `markers` that are on the map.
    fn marker_cells(&self, markers: impl IntoIterator<Item = i32>) -> Vec<(i32, i32)> {
        markers
            .into_iter()
            .filter_map(|m| self.marker_cell(m))
            .map(|(x, z)| (x as i32, z as i32))
            .collect()
    }

    /// `u` is on guard round one of `cells`: it has the ring there for its order. One that only stands is not.
    fn guards_ring_at(&self, u: &Unit, cells: &[(i32, i32)]) -> bool {
        u.queued_patrol()
            .front()
            .and_then(|p| self.patrol_ring(p))
            .is_some_and(|cell| cells.contains(&cell))
    }

    /// What the group still lacks (those on guard at its markers count), the free ones of each kind nearest its first marker, sent there: into the tribe's
    /// building on that cell or onto it when it only stands, claimed for good (`Unit::post`), else to guard it (its ring, `campfire::GuardRing`, then the second marker's
    /// should the first be lost). With nobody free the group is dropped, not kept waiting [exe].
    fn ai_send_guards(&mut self, owner: TribeId, group: GuardGroup) {
        let Some(at) = self.marker_pos(group.m1) else {
            return;
        };
        let cells = self.marker_cells(std::iter::once(group.m1).chain(group.m2));
        let present = self
            .units
            .iter()
            .filter(|u| u.owner == owner && u.is_alive() && self.guards_ring_at(u, &cells))
            .count();
        let missing = topped_up(group.troops, present);
        let recruits = if group.ghosts {
            self.guard_ghosts(owner, missing.iter().map(|&n| n as usize).sum())
        } else {
            self.guard_recruits(owner, missing, at)
        };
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
            self.guard_cells(owner, &recruits, cells);
        }
    }

    /// `owner`'s first `n` free ghosts, of any kind, in the units' order [exe].
    fn guard_ghosts(&self, owner: TribeId, n: usize) -> Vec<UnitId> {
        self.units
            .iter()
            .filter(|u| u.owner == owner && u.statuses.ghost && can_guard(u))
            .map(|u| u.id)
            .take(n)
            .collect()
    }

    /// Up to `troops` of each kind of `owner`'s free people, by the computer's worker pick round `at` (`ai_pick`).
    fn guard_recruits(&self, owner: TribeId, troops: [u8; 4], at: (u16, u16)) -> Vec<UnitId> {
        let mut recruits = Vec::new();
        for (kind, n) in TROOP_KINDS.into_iter().zip(troops) {
            recruits.extend(
                self.ai_pick(at, n as usize, crate::ai_pick::Skip::default(), |u| {
                    u.owner == owner && u.kind == kind && !u.statuses.ghost && can_guard(u)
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
    fn those_on_guard_come_off_the_counts_braves_first() {
        assert_eq!(topped_up([2, 1, 3, 1], 0), [2, 1, 3, 1]);
        assert_eq!(topped_up([2, 1, 3, 1], 4), [0, 0, 2, 1]);
        assert_eq!(topped_up([2, 1, 3, 1], 9), [0; 4]);
    }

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
