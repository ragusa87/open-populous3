//! Formations (rev/orders.md "Formations, guard posts and sidestepping" and "Formation membership: exact type
//! match, never mixed" [exe]; units.md "Formations"): a block of one tribe's walkers of one person kind, all on a
//! plain move order heading the same way, marching straight behind a leader on a fixed heading. It forms on the way
//! (`GameMap::tend_formations`'s join pass: a walker of 24 turns or more joins a compatible formation near it or
//! makes one with the others around it), and breaks up as its members near their own targets, each walking the
//! rest of the way alone to its own standing spot.
//!
//! Unlike a fight or a challenge (coordinator.rs), a formation does not own what its members are doing: they keep
//! their own walk and its target. Each turn it only tells each one how to move instead of following its route
//! (`WorldEvent::Led`, a `Lead`), so it keeps its own member list and is its own typed list on `GameMap`
//! (architecture.md "The tick") rather than a `Coordinator` kind. It ticks before the units, so a lead is used the
//! same turn it is given.

use crate::angle;
use crate::event::WorldEvent;
use crate::map::{GameMap, Lcg, torus_dist2};
use crate::time::{Countdown, Ticks};
use crate::tribes::TribeId;
use crate::unit::{Action, Unit, UnitId, UnitKind, torus_delta};

/// The most members one formation holds ("Formations, guard posts and sidestepping" [exe]).
pub const MAX_MEMBERS: usize = 11;
/// Turns a walker must have walked before it may join or make one, and the wait after any attempt or drop out.
pub const WALKED_TO_JOIN: u8 = 24;
pub const COOLDOWN: u8 = 24;
/// Headings within this many `angle::TURN` steps count as the same.
pub const SAME_HEADING: u32 = 113;
/// How far around a walker (in cells, rings 0 to 3) it looks for others to make a formation with.
pub const RINGS: i32 = 3;
/// A walker joins an existing formation whose point is closer than this on both axes.
pub const JOIN_REACH: i32 = 2104;
/// A member this close to its slot is in place; the leader this close to the point lets the point move on.
pub const IN_PLACE: i32 = 72;
/// Slots handed out: indices below this (index 11 never is, the original's `< 11` test).
pub const SLOTS_GIVEN: usize = 11;
/// A joiner's slot may be this much farther (squared world units) from the destination than the joiner is.
pub const JOIN_SLACK: i64 = 64;
/// A member this close to its own target on both axes leaves to walk the rest alone.
pub const NEAR_TARGET: i32 = 568;
/// A member further than this from its slot leaves.
pub const STRAYED: i32 = 2048;
/// The grid's spacing between rows and columns (world units).
pub const GRID_PITCH: i32 = 288;
/// The wedge's unit (world units).
pub const WEDGE_UNIT: i32 = 128;
/// The grid/wedge rhythm: a draw every `SHAPE_TIMER` + rand & `SHAPE_TIMER_RAND` turns, a 1 in `WEDGE_ODDS` switch
/// to the wedge for `WEDGE_TURNS`, then back to the grid for `GRID_AFTER_WEDGE` + rand & `GRID_AFTER_WEDGE_RAND`.
pub const SHAPE_TIMER: u32 = 32;
pub const SHAPE_TIMER_RAND: u32 = 31;
pub const WEDGE_ODDS: u32 = 8;
pub const WEDGE_TURNS: u32 = 64;
pub const GRID_AFTER_WEDGE: u32 = 24;
pub const GRID_AFTER_WEDGE_RAND: u32 = 7;

/// Slots as `(across, along)`: across to the right of the heading, along it (negative: behind the point). Grid: 4
/// rows of 3 behind the point, the centre column first in each row. Slot 0, the point itself, is the leader's.
const GRID: [(i32, i32); 12] = {
    let mut g = [(0, 0); 12];
    let cols = [0, -1, 1];
    let mut k = 0;
    while k < 12 {
        g[k] = (cols[k % 3] * GRID_PITCH, -((k / 3) as i32) * GRID_PITCH);
        k += 1;
    }
    g
};
/// Wedge: the tip, its two arms, then the back row, in `WEDGE_UNIT`s.
const WEDGE: [(i32, i32); 12] = [
    (0, 0),
    (-1, -1),
    (1, -1),
    (-2, -2),
    (2, -2),
    (-3, -3),
    (3, -3),
    (0, -3),
    (-1, -3),
    (1, -3),
    (-2, -3),
    (2, -3),
];

/// The formation's layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Shape {
    Grid,
    Wedge,
}

/// How a member moves this turn instead of following its own route (`Unit::follow_lead`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Lead {
    /// In its slot, the leader not in place: it stands.
    Wait,
    /// Straight at `to` at `speed`, whatever its route says.
    Go { to: (u16, u16), speed: i32 },
    /// Out of its formation: it walks on alone, and waits `COOLDOWN` turns before joining another.
    Left,
}

/// A marching block of one tribe's people of one kind (module doc).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Formation {
    pub owner: TribeId,
    /// The person kind every member is: the leader's, set once.
    pub kind: UnitKind,
    /// The first leader's own destination, copied once: the joining test measures slots against it.
    pub target: (u16, u16),
    /// The point slot 0 stands on, moving along `heading`.
    pub at: (u16, u16),
    /// Fixed at creation: the leader's heading towards its own target, in `angle::TURN` steps.
    pub heading: u32,
    /// Fixed at creation: the leader's speed and a sixteenth.
    pub speed: i32,
    /// The leader's own speed (`Unit::speed`): a straggler catches up at half as much again.
    pub base_speed: i32,
    pub shape: Shape,
    /// Turns until the next grid/wedge draw (or, in the wedge, until it goes back to the grid).
    pub shape_left: Countdown,
    /// Each member with its slot; after a drop, each column closes up front to back (`close_up`). The leader is
    /// whoever holds slot 0 (`leader`): never stored.
    pub members: Vec<(UnitId, usize)>,
}

/// A walker's heading towards its own target, if it is walking.
pub fn heading_of(u: &Unit) -> Option<u32> {
    let Action::Walking { to } = u.action else {
        return None;
    };
    let (dx, dz) = (torus_delta(u.x, to.0), torus_delta(u.z, to.1));
    ((dx, dz) != (0, 0)).then(|| angle::atan2(dz, dx).steps())
}

/// Whether two headings are within `SAME_HEADING` of each other.
pub fn same_heading(a: u32, b: u32) -> bool {
    let d = a.wrapping_sub(b) % angle::TURN;
    d.min(angle::TURN - d) <= SAME_HEADING
}

/// Whether `u` may be in a formation at all: a tribe's person (not a wildman or an angel) walking on a plain move
/// order (the original's "wants formation" order kinds: ours, the plain move only), out in the open, on the ground,
/// its way there not leading elsewhere first (`on_course`).
pub fn may_march(u: &Unit) -> bool {
    u.owner.tribe().is_some()
        && !matches!(u.kind, UnitKind::Wildman | UnitKind::AngelOfDeath)
        && matches!(u.action, Action::Walking { .. })
        && u.plain_walk()
        && u.inside.is_none()
        && u.aboard.is_none()
        && !u.motion.airborne()
        && on_course(u)
}

/// Whether `u` walks towards its target now: the next point of its route lies the same way. A formation marches
/// straight, so one going round a bay or a cliff would be led back into it (units.md "Formations", a guess).
fn on_course(u: &Unit) -> bool {
    heading_of(u).is_some_and(|heading| {
        u.next_waypoint().is_none_or(|next| {
            let (dx, dz) = delta((u.x, u.z), next);
            (dx, dz) == (0, 0) || same_heading(heading, angle::atan2(dz, dx).steps())
        })
    })
}

/// The `(dx, dz)` distance on the torus from `a` to `b`, both axes.
fn delta(a: (u16, u16), b: (u16, u16)) -> (i32, i32) {
    (torus_delta(a.0, b.0), torus_delta(a.1, b.1))
}

fn within(a: (u16, u16), b: (u16, u16), r: i32) -> bool {
    torus_dist2(a, b) <= (r as i64).pow(2)
}

/// The timer of a new grid spell: `SHAPE_TIMER` + rand & `SHAPE_TIMER_RAND`.
fn grid_timer(rng: &mut Lcg) -> Countdown {
    Countdown::new(Ticks::new(
        SHAPE_TIMER + (rng.next_u32() & SHAPE_TIMER_RAND),
    ))
}

impl Formation {
    /// A new formation of `kind` led by `leader` from where it stands towards `target`, `heading` fixed; no members
    /// yet besides it.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        owner: TribeId,
        kind: UnitKind,
        base_speed: i32,
        leader: UnitId,
        at: (u16, u16),
        target: (u16, u16),
        heading: u32,
        rng: &mut Lcg,
    ) -> Self {
        let speed = base_speed + base_speed / 16;
        Formation {
            owner,
            kind,
            target,
            at,
            heading,
            speed,
            base_speed,
            shape: Shape::Grid,
            shape_left: grid_timer(rng),
            members: vec![(leader, 0)],
        }
    }

    /// The member in slot 0.
    pub fn leader(&self) -> Option<UnitId> {
        self.members.iter().find(|m| m.1 == 0).map(|m| m.0)
    }

    /// The lowest free slot index below `SLOTS_GIVEN`.
    pub fn first_free(&self) -> Option<usize> {
        (0..SLOTS_GIVEN).find(|k| self.members.iter().all(|&(_, s)| s != *k))
    }

    /// Where slot `k` stands now: its offset in the current shape, turned to the heading, from `at`. Public for the
    /// client's debug overlay (F4).
    pub fn slot(&self, k: usize) -> (u16, u16) {
        let (across, along) = match self.shape {
            Shape::Grid => GRID[k % GRID.len()],
            Shape::Wedge => {
                let (a, b) = WEDGE[k % WEDGE.len()];
                (a * WEDGE_UNIT, b * WEDGE_UNIT)
            }
        };
        let (dx, dz) = angle::rotate((along, across), self.heading);
        (
            self.at.0.wrapping_add(dx as u16),
            self.at.1.wrapping_add(dz as u16),
        )
    }

    /// Whether `id` is a member.
    pub fn has(&self, id: UnitId) -> bool {
        self.members.iter().any(|&(m, _)| m == id)
    }

    pub fn is_full(&self) -> bool {
        self.members.len() >= MAX_MEMBERS
    }

    /// Adds `id` on the lowest free slot, as at creation. False when full.
    pub(crate) fn enlist(&mut self, id: UnitId) -> bool {
        if self.has(id) {
            return false;
        }
        let Some(k) = self.first_free() else {
            return false;
        };
        self.members.push((id, k));
        true
    }

    /// A walker at `pos` bound for `to` joins on the lowest free slot only if that slot is no farther from the
    /// formation's destination than it is from its own (`JOIN_SLACK`): one already ahead never falls back. Whether
    /// it joined.
    pub(crate) fn try_join(&mut self, id: UnitId, pos: (u16, u16), to: (u16, u16)) -> bool {
        let Some(k) = self.first_free() else {
            return false;
        };
        if torus_dist2(self.target, self.slot(k)) - torus_dist2(to, pos) > JOIN_SLACK {
            return false;
        }
        self.enlist(id)
    }

    /// After a drop: in each column (slots c, c+3, c+6, c+9) an empty slot takes the first member behind it; with slot
    /// 0 still empty, slot 1, else slot 2, steps into it and its column closes up the same way.
    pub fn close_up(&mut self) {
        let close_column = |members: &mut Vec<(UnitId, usize)>, c: usize| {
            let mut column: Vec<usize> = members
                .iter()
                .filter(|m| m.1 % 3 == c)
                .map(|m| m.1)
                .collect();
            column.sort_unstable();
            for (row, slot) in column.into_iter().enumerate() {
                let to = c + 3 * row;
                if let Some(m) = members.iter_mut().find(|m| m.1 == slot) {
                    m.1 = to;
                }
            }
        };
        for c in 0..3 {
            close_column(&mut self.members, c);
        }
        if self.leader().is_none()
            && let Some(c) = [1, 2]
                .into_iter()
                .find(|&k| self.members.iter().any(|m| m.1 == k))
        {
            if let Some(m) = self.members.iter_mut().find(|m| m.1 == c) {
                m.1 = 0;
            }
            close_column(&mut self.members, c);
        }
    }

    /// Whether a walker of `kind` heading `heading` from `pos` may join this one.
    pub fn welcomes(&self, owner: TribeId, kind: UnitKind, pos: (u16, u16), heading: u32) -> bool {
        let (dx, dz) = delta(self.at, pos);
        self.owner == owner
            && self.kind == kind
            && dx.abs() < JOIN_REACH
            && dz.abs() < JOIN_REACH
            && same_heading(self.heading, heading)
            && self.first_free().is_some()
    }

    /// Why a member leaves this turn, if it does: gone or no longer on its walk (arrived, a new order, blown,
    /// thrown), a refused step (ours stands in for the original's sidestep), its own target near on both axes, its
    /// heading off the formation's, or strayed far from its slot.
    fn leaves(&self, u: Option<&Unit>, slot: usize) -> bool {
        let Some(u) = u else { return true };
        if !may_march(u) || u.lead_refused() {
            return true;
        }
        let Action::Walking { to } = u.action else {
            return true;
        };
        let (dx, dz) = delta((u.x, u.z), to);
        if dx.abs() <= NEAR_TARGET && dz.abs() <= NEAR_TARGET {
            return true;
        }
        if !heading_of(u).is_some_and(|h| same_heading(h, self.heading)) {
            return true;
        }
        !within((u.x, u.z), self.slot(slot), STRAYED)
    }

    /// Its turn: members that leave are let go (`Lead::Left`) and the columns close up (`close_up`: the leader is
    /// whoever then holds slot 0, a row behind the point, so the others wait for it); then each remaining member is
    /// led towards its slot, the point moving on along the heading once the leader is in place; the shape's rhythm
    /// runs. `finished`: one member or none left, the rest let go.
    pub(crate) fn tick(&mut self, world: &GameMap, rng: &mut Lcg) -> (bool, Vec<WorldEvent>) {
        let mut events = Vec::new();
        let before = std::mem::take(&mut self.members);
        let count = before.len();
        for (id, slot) in before {
            if self.leaves(world.unit(id), slot) {
                events.push(WorldEvent::Led {
                    unit: id,
                    lead: Lead::Left,
                });
            } else {
                self.members.push((id, slot));
            }
        }
        if self.members.len() <= 1 {
            events.extend(self.members.drain(..).map(|(unit, _)| WorldEvent::Led {
                unit,
                lead: Lead::Left,
            }));
            return (true, events);
        }
        if self.members.len() < count {
            self.close_up();
        }
        let Some(leader) = self.leader() else {
            events.extend(self.members.drain(..).map(|(unit, _)| WorldEvent::Led {
                unit,
                lead: Lead::Left,
            }));
            return (true, events);
        };
        let pos = |id: UnitId| world.unit(id).map(|u| (u.x, u.z));
        let leader_in_place = pos(leader).is_some_and(|p| within(p, self.at, IN_PLACE));
        let in_place: Vec<bool> = self
            .members
            .iter()
            .map(|&(id, k)| pos(id).is_some_and(|p| within(p, self.slot(k), IN_PLACE)))
            .collect();
        if leader_in_place {
            let (dx, dz) = angle::rotate((self.speed, 0), self.heading);
            self.at = (
                self.at.0.wrapping_add(dx as u16),
                self.at.1.wrapping_add(dz as u16),
            );
        }
        for (&(id, k), &here) in self.members.iter().zip(&in_place) {
            let lead = match (here, leader_in_place) {
                (true, true) => Lead::Go {
                    to: self.slot(k),
                    speed: self.speed,
                },
                (true, false) => Lead::Wait,
                (false, _) => Lead::Go {
                    to: self.slot(k),
                    speed: self.base_speed * 3 / 2,
                },
            };
            events.push(WorldEvent::Led { unit: id, lead });
        }
        self.tick_shape(rng);
        (false, events)
    }

    /// The grid/wedge rhythm: at the end of a grid spell, a 1 in `WEDGE_ODDS` draw switches to the wedge for
    /// `WEDGE_TURNS`, else a new grid spell; at the end of the wedge, back to the grid.
    fn tick_shape(&mut self, rng: &mut Lcg) {
        if !self.shape_left.tick() {
            return;
        }
        (self.shape, self.shape_left) = match self.shape {
            Shape::Grid if rng.next_u32().is_multiple_of(WEDGE_ODDS) => {
                (Shape::Wedge, Countdown::new(Ticks::new(WEDGE_TURNS)))
            }
            Shape::Grid => (Shape::Grid, grid_timer(rng)),
            Shape::Wedge => (
                Shape::Grid,
                Countdown::new(Ticks::new(
                    GRID_AFTER_WEDGE + (rng.next_u32() & GRID_AFTER_WEDGE_RAND),
                )),
            ),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::slots::cell_centre;
    use crate::unit::Order;

    const C: i32 = pop3_format::MAP_SIZE as i32 / 2;

    /// The units sandbox with no one in it, and `n` braves of Blue's spawned in a column at `x` (cells), all sent
    /// to `to` (cells) on a plain move order.
    fn walkers(n: usize, x: i32, to: (i32, i32)) -> (GameMap, Vec<UnitId>) {
        let mut map = GameMap::sandbox_units();
        map.units.clear();
        map.trees.clear();
        let to = cell_centre(to);
        let ids = (0..n as i32)
            .map(|k| {
                let id = map
                    .spawn(TribeId::Blue, UnitKind::Brave, cell_centre((x, C + k)))
                    .id;
                map.unit_mut(id)
                    .unwrap()
                    .order(Order::MoveTo { x: to.0, z: to.1 });
                id
            })
            .collect();
        (map, ids)
    }

    /// A formation of `ids` led by the first, heading `+x`, at its leader.
    fn formation(map: &GameMap, ids: &[UnitId]) -> Formation {
        let l = map.unit(ids[0]).unwrap();
        let mut f = Formation::new(
            TribeId::Blue,
            UnitKind::Brave,
            UnitKind::Brave.default_speed(),
            ids[0],
            (l.x, l.z),
            (60000, l.z),
            0,
            &mut Lcg(1),
        );
        for &id in &ids[1..] {
            assert!(f.enlist(id));
        }
        f
    }

    #[test]
    fn walkers_going_round_a_bay_are_not_led_back_into_it() {
        let (mut map, ids) = walkers(3, C + 1, (C + 16, C + 1));
        // The sea before them and on both sides: a dead end 16 cells long, open behind them.
        let size = map.terrain.size() as i32;
        for z in 0..size {
            for x in 0..size {
                let wall = (C + 5..C + 11).contains(&x) && (C - 9..C + 12).contains(&z);
                let sides = (C - 11..C + 11).contains(&x)
                    && ((C - 9..C - 3).contains(&z) || (C + 6..C + 12).contains(&z));
                let height = if wall || sides { 0 } else { 40 };
                map.terrain.set(x, z, height);
            }
        }
        let mut blocks = 0;
        for _ in 0..1200 {
            map.tick();
            blocks += map.formations.len();
        }
        for id in ids {
            let u = map.unit(id).unwrap();
            assert_eq!(u.action, Action::Idle, "there, at {:?}", u.cell());
        }
        assert!(blocks > 0, "they march together where the way is straight");
    }

    #[test]
    fn slot_0_is_the_point_and_the_grid_rows_stand_behind_it() {
        let mut f = Formation::new(
            TribeId::Blue,
            UnitKind::Brave,
            UnitKind::Brave.default_speed(),
            UnitId::from_raw(1),
            (1000, 1000),
            (9000, 1000),
            0,
            &mut Lcg(0),
        );
        assert_eq!(f.slot(0), (1000, 1000));
        assert_eq!(
            f.slot(1),
            (1000, 1000 - GRID_PITCH as u16),
            "the first row's left"
        );
        assert_eq!(f.slot(2), (1000, 1000 + GRID_PITCH as u16), "and right");
        assert_eq!(
            f.slot(3),
            (1000 - GRID_PITCH as u16, 1000),
            "the second row behind, heading +x"
        );
        assert_eq!(
            f.slot(9),
            (1000 - 3 * GRID_PITCH as u16, 1000),
            "the fourth row"
        );
        f.shape = Shape::Wedge;
        assert_eq!(f.slot(0), (1000, 1000), "the wedge's tip");
        assert_eq!(
            f.slot(5),
            (1000 - 3 * WEDGE_UNIT as u16, 1000 - 3 * WEDGE_UNIT as u16),
            "its left arm's end"
        );
        f.heading = angle::TURN / 4;
        assert_eq!(
            f.slot(3),
            (1000 + 2 * WEDGE_UNIT as u16, 1000 - 2 * WEDGE_UNIT as u16),
            "the wedge's slot 3 turned to +z: behind is -z"
        );
    }

    #[test]
    fn headings_compare_across_the_wrap() {
        assert!(same_heading(2040, 50));
        assert!(same_heading(0, SAME_HEADING));
        assert!(!same_heading(0, SAME_HEADING + 1));
        assert!(!same_heading(angle::TURN - SAME_HEADING - 1, 0));
    }

    #[test]
    fn eleven_members_at_most() {
        let (map, ids) = walkers(12, C - 10, (C + 14, C));
        let mut f = formation(&map, &ids[..11]);
        assert!(f.is_full());
        assert!(!f.enlist(ids[11]));
        let slots: std::collections::BTreeSet<usize> = f.members.iter().map(|&(_, k)| k).collect();
        assert_eq!(slots.len(), 11, "one slot each");
    }

    #[test]
    fn the_leader_in_place_moves_the_point_on_and_the_members_follow() {
        let (map, ids) = walkers(3, C - 10, (C + 14, C));
        let mut f = formation(&map, &ids);
        let at = f.at;
        let (finished, events) = f.tick(&map, &mut Lcg(1));
        assert!(!finished);
        assert_eq!(
            f.at,
            (at.0 + f.speed as u16, at.1),
            "on along +x by its speed"
        );
        assert_eq!(
            events[0],
            WorldEvent::Led {
                unit: ids[0],
                lead: Lead::Go {
                    to: f.slot(0),
                    speed: f.speed
                }
            }
        );
        let away = |e: &WorldEvent| matches!(e, WorldEvent::Led { lead: Lead::Go { speed, .. }, .. } if *speed == UnitKind::Brave.default_speed() * 3 / 2);
        assert!(
            events[1..].iter().all(away),
            "the others hurry to their slots: {events:?}"
        );
    }

    #[test]
    fn members_in_place_wait_for_a_leader_out_of_place() {
        let (mut map, ids) = walkers(2, C - 10, (C + 14, C));
        let mut f = formation(&map, &ids);
        let slot = f.slot(f.members[1].1);
        let (l, m) = (ids[0], ids[1]);
        (map.unit_mut(m).unwrap().x, map.unit_mut(m).unwrap().z) = slot;
        map.unit_mut(l).unwrap().x -= 300;
        let at = f.at;
        let (_, events) = f.tick(&map, &mut Lcg(1));
        assert_eq!(f.at, at, "the point holds");
        assert!(
            events.contains(&WorldEvent::Led {
                unit: m,
                lead: Lead::Wait
            }),
            "{events:?}"
        );
    }

    #[test]
    fn a_member_near_its_own_target_leaves_and_the_last_one_dissolves_it() {
        let (mut map, ids) = walkers(3, C - 10, (C + 14, C));
        let mut f = formation(&map, &ids);
        let near = cell_centre((C - 9, C + 2));
        map.unit_mut(ids[2]).unwrap().order(Order::MoveTo {
            x: near.0,
            z: near.1,
        });
        let (finished, events) = f.tick(&map, &mut Lcg(1));
        assert!(!finished && !f.has(ids[2]));
        assert!(events.contains(&WorldEvent::Led {
            unit: ids[2],
            lead: Lead::Left
        }));
        map.unit_mut(ids[1]).unwrap().action = Action::Idle;
        let (finished, events) = f.tick(&map, &mut Lcg(1));
        assert!(finished && f.members.is_empty(), "one left: dissolved");
        assert!(
            events.contains(&WorldEvent::Led {
                unit: ids[0],
                lead: Lead::Left
            }),
            "the last one let go too: {events:?}"
        );
    }

    #[test]
    fn a_member_heading_off_or_strayed_far_leaves() {
        let (mut map, ids) = walkers(4, C - 10, (C + 14, C));
        let mut f = formation(&map, &ids);
        let off = cell_centre((C - 10, C + 20));
        map.unit_mut(ids[2])
            .unwrap()
            .order(Order::MoveTo { x: off.0, z: off.1 });
        map.unit_mut(ids[3]).unwrap().x -= 2 * STRAYED as u16;
        f.tick(&map, &mut Lcg(1));
        assert_eq!(
            f.members.iter().map(|&(id, _)| id).collect::<Vec<_>>(),
            ids[..2],
            "heading off and strayed: gone"
        );
    }

    fn formation_with_slots(slots: &[usize]) -> Formation {
        let mut f = Formation::new(
            TribeId::Blue,
            UnitKind::Brave,
            UnitKind::Brave.default_speed(),
            UnitId::from_raw(100),
            (0, 0),
            (9000, 0),
            0,
            &mut Lcg(0),
        );
        f.members = slots
            .iter()
            .map(|&k| (UnitId::from_raw(k as u32 + 1), k))
            .collect();
        f
    }

    fn slot_of(f: &Formation, raw: u32) -> usize {
        f.members.iter().find(|m| m.0.raw() == raw).unwrap().1
    }

    #[test]
    fn the_member_behind_the_leader_steps_up_and_its_column_closes() {
        let mut f = formation_with_slots(&[1, 2, 3, 6, 9, 4]);
        f.close_up();
        assert_eq!(f.leader().map(|l| l.raw()), Some(4), "slot 3 steps up");
        assert_eq!((slot_of(&f, 7), slot_of(&f, 10)), (3, 6));
        assert_eq!(slot_of(&f, 5), 4, "the left column was already closed");
    }

    #[test]
    fn an_empty_centre_column_hands_slot_0_across_to_slot_1() {
        let mut f = formation_with_slots(&[1, 4, 2]);
        f.close_up();
        assert_eq!(f.leader().map(|l| l.raw()), Some(2), "slot 1 steps across");
        assert_eq!(slot_of(&f, 5), 1, "its column closes up");
        assert_eq!(slot_of(&f, 3), 2);
    }

    #[test]
    fn a_joiner_takes_the_lowest_free_slot_only_if_it_is_no_farther_from_the_target() {
        let mut f = formation_with_slots(&[0, 1]);
        let behind = (65336, 300);
        assert!(f.try_join(UnitId::from_raw(50), behind, (9000, 300)));
        assert_eq!(slot_of(&f, 50), 2);
        let ahead = (8000, 0);
        assert!(
            !f.try_join(UnitId::from_raw(51), ahead, (9000, 0)),
            "never falls back"
        );
    }

    #[test]
    fn slot_11_is_never_handed_out() {
        let f = formation_with_slots(&(0..11).collect::<Vec<_>>());
        assert_eq!(f.first_free(), None);
    }

    #[test]
    fn a_wedge_lasts_its_turns_then_the_grid_comes_back() {
        let mut f = Formation::new(
            TribeId::Blue,
            UnitKind::Brave,
            UnitKind::Brave.default_speed(),
            UnitId::from_raw(1),
            (0, 0),
            (9000, 0),
            0,
            &mut Lcg(0),
        );
        let mut rng = Lcg(7);
        let shapes: Vec<Shape> = (0..4000)
            .map(|_| {
                f.tick_shape(&mut rng);
                f.shape
            })
            .collect();
        let runs: Vec<(Shape, usize)> = shapes
            .chunk_by(|a, b| a == b)
            .map(|r| (r[0], r.len()))
            .collect();
        let wedges: Vec<usize> = runs
            .iter()
            .filter(|r| r.0 == Shape::Wedge)
            .map(|r| r.1)
            .collect();
        assert!(wedges.len() > 3, "now and then: {runs:?}");
        assert!(
            wedges[..wedges.len() - 1]
                .iter()
                .all(|&n| n == WEDGE_TURNS as usize),
            "{wedges:?}"
        );
    }
}
