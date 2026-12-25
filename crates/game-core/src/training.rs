//! Training (rev/buildings.md "Training buildings"): a follower inside a built training unit of its tribe sets
//! the building's cost (`train_cost`); the mana distribution fills its store (`crate::production`), and once the
//! store reaches the cost the trainee is replaced by a new person of the building's kind at the door. Ordered out
//! before, it leaves unchanged and the store is given back (`Production::refund`).

use crate::balance::Training;
use crate::building::{Building, BuildingId, BuildingKind, DOOR_GAP, Stage};
use crate::map::GameMap;
use crate::slots;
use crate::time::Every;
use crate::tribes::Controller;
use crate::unit::{Action, Inside, Order, UnitId, UnitKind};

/// The queue's spots are this far apart along the walls: a quarter cell ("The queue at the door" [exe]).
pub const QUEUE_STEP: i32 = 128;
/// One lap of the walls full, the queue goes on this much further out [ours: past one lap is not traced].
pub const QUEUE_ROW: i32 = 192;
/// Coming within this of the door on both axes, someone sent in goes straight in or joins the queue ("The queue at
/// the door" [exe]: 2.6 cells).
pub const QUEUE_REACH: i32 = 0x538;

/// Turns a queued person waits before following the one ahead: the queue moves up as a ripple ("The queue at the
/// door" [exe]).
pub const RIPPLE: u8 = 2;
/// How often someone at its spot who would come out unchanged lets the one behind, who would train, pass (same
/// section [exe]).
pub const LET_PASS_EVERY: Every = Every::new(16);

/// Where someone queued stands: its `rank`, and the turns left before it moves up one, 0 while it has nowhere to go.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Rank {
    pub unit: UnitId,
    pub rank: u16,
    pub wait: u8,
}

/// `queue`'s ranks a turn on from `ranks`: someone new stands right behind the last, anyone with a gap ahead moves
/// into it `RIPPLE` turns after it opened. Two who swapped places keep the ranks of those places.
pub fn move_up(ranks: &[Rank], queue: &[UnitId]) -> Vec<Rank> {
    let mut held: Vec<Rank> = queue
        .iter()
        .filter_map(|u| ranks.iter().find(|r| r.unit == *u).copied())
        .collect();
    held.sort_by_key(|r| r.rank);
    let mut held = held.into_iter();
    let mut out: Vec<Rank> = Vec::with_capacity(queue.len());
    for &unit in queue {
        let next = out.last().map_or(0, |r| r.rank + 1);
        let known = ranks.iter().any(|r| r.unit == unit);
        let mut r = known.then(|| held.next()).flatten().map_or(
            Rank {
                unit,
                rank: next,
                wait: 0,
            },
            |r| Rank { unit, ..r },
        );
        if r.rank > next {
            match r.wait {
                0 => r.wait = RIPPLE,
                1 => (r.rank, r.wait) = (next, 0),
                _ => r.wait -= 1,
            }
        }
        out.push(r);
    }
    out
}

/// Where the queue's `rank`-th person stands (0: the head, a step beside the door, which stays free for whoever goes
/// in or out): along the building's walls from abreast of its door,
/// a lap of spots at the door's distance, then the next lap further out, turning the other way [ours], like a snake.
pub fn queue_spot(b: &Building, rank: usize) -> (u16, u16) {
    let f = b.kind.footprint();
    let aside = b.local_door().0 - f.offset.0;
    let mut rank = rank as i32 + 1;
    for ring in 0.. {
        let (hx, hz) = (
            f.half.0 + DOOR_GAP + ring * QUEUE_ROW,
            f.half.1 + DOOR_GAP + ring * QUEUE_ROW,
        );
        let lap = 4 * (hx + hz);
        let spots = lap / QUEUE_STEP;
        if rank >= spots {
            rank -= spots;
            continue;
        }
        let d = if ring % 2 == 0 {
            rank * QUEUE_STEP
        } else {
            (lap - rank * QUEUE_STEP) % lap
        };
        let d = (d + aside).rem_euclid(lap);
        let (lx, lz) = along_walls(hx, hz, d);
        return b.local_point((f.offset.0 + lx, f.offset.1 + lz));
    }
    unreachable!()
}

/// The spots of `b`'s queue from rank `have.len()` up to `n`, after those already found (`have`), on `ground`:
/// each the next of the chain round the walls (`queue_spot`), or, when that one is on ground nobody can walk on
/// (another building, the sea) or already someone's, the nearest free spot within `NEAREST_REACH` of it; failing
/// that, one near the door [user's account of the game].
pub fn queue_spots_from(
    ground: &impl crate::path::Ground,
    b: &Building,
    have: &[(u16, u16)],
    n: usize,
) -> Vec<(u16, u16)> {
    let mut taken: std::collections::BTreeSet<(u16, u16)> = have.iter().copied().collect();
    let mut out = Vec::new();
    for rank in have.len()..n {
        let wanted = queue_spot(b, rank);
        let at = nearest_free(ground, wanted, &taken)
            .or_else(|| nearest_free(ground, b.door(), &taken))
            .unwrap_or(wanted);
        taken.insert(at);
        out.push(at);
    }
    out
}

/// How far (spots) a queue spot is looked for around an unwalkable one: two cells.
const NEAREST_REACH: i32 = 2 * slots::PER_CELL;

/// `at` if it is walkable and free, else the nearest spot centre within `NEAREST_REACH` that is (ties by row, then
/// column).
fn nearest_free(
    ground: &impl crate::path::Ground,
    at: (u16, u16),
    taken: &std::collections::BTreeSet<(u16, u16)>,
) -> Option<(u16, u16)> {
    let walkable = |p: (u16, u16)| {
        ground.passable(
            crate::path::Mobility::Walk,
            slots::spot_cell(slots::spot_of(p)),
        )
    };
    if walkable(at) && !taken.contains(&at) {
        return Some(at);
    }
    let target = slots::spot_of(at);
    let r = NEAREST_REACH;
    (-r..=r)
        .flat_map(|dz| (-r..=r).map(move |dx| (dx, dz)))
        .map(|(dx, dz)| {
            (
                slots::spot_centre((target.0 + dx, target.1 + dz)),
                dx * dx + dz * dz,
                (dz, dx),
            )
        })
        .filter(|&(p, _, _)| walkable(p) && !taken.contains(&p))
        .min_by_key(|&(_, d, tie)| (d, tie))
        .map(|(p, _, _)| p)
}

/// The point `d` along the rectangle `±hx × ±hz` (its own frame), from the middle of its -z side (the door's),
/// going towards +x first.
fn along_walls(hx: i32, hz: i32, d: i32) -> (i32, i32) {
    let legs = [
        (hx, (1, 0)),
        (2 * hz, (0, 1)),
        (2 * hx, (-1, 0)),
        (2 * hz, (0, -1)),
        (hx, (1, 0)),
    ];
    let (mut x, mut z, mut left) = (0, -hz, d);
    for (len, (dx, dz)) in legs {
        let step = left.min(len);
        (x, z) = (x + dx * step, z + dz * step);
        left -= step;
        if left == 0 {
            break;
        }
    }
    (x, z)
}

/// How often an idle training hut checks whether its occupant gives way ("The queue at the door" [exe]: every 16
/// turns).
pub const GIVE_WAY_EVERY: Every = Every::new(16);

/// Whether someone of `kind` inside a hut training `output` trains nothing and gives way to a brave waiting: already
/// of the output kind, or a shaman ("The queue at the door", "A specialist inside an idle training hut gives way").
pub fn gives_way(kind: UnitKind, output: UnitKind) -> bool {
    kind == output || kind == UnitKind::Shaman
}

/// The queue after a hut's occupant gave way: when its head would train nothing either, the leading run of such
/// people go to the back (their order restarts) - only if someone behind them would train; None when nobody queued
/// would train, so the occupant stays.
pub fn queue_after_giving_way(
    queue: &[(UnitId, UnitKind)],
    output: UnitKind,
) -> Option<Vec<UnitId>> {
    let run = queue.iter().take_while(|q| gives_way(q.1, output)).count();
    if run == queue.len() {
        return None;
    }
    Some(
        queue[run..]
            .iter()
            .chain(&queue[..run])
            .map(|q| q.0)
            .collect(),
    )
}

/// The kind a building trains, None for the others.
pub fn trains(kind: BuildingKind) -> Option<UnitKind> {
    match kind {
        BuildingKind::Temple => Some(UnitKind::Preacher),
        BuildingKind::SpyTraining => Some(UnitKind::Spy),
        BuildingKind::WarriorTraining => Some(UnitKind::Warrior),
        BuildingKind::FirewarriorTraining => Some(UnitKind::Firewarrior),
        _ => None,
    }
}

/// Mana to train one `kind` (`HUMAN_TRAIN_MANA_<P>`, a computer player's `CP_TRAIN_MANA_<P>`).
pub fn train_mana(training: &Training, kind: UnitKind, by: Controller) -> u32 {
    let computer = by == Controller::Computer;
    match (kind, computer) {
        (UnitKind::Warrior, false) => training.warrior_mana,
        (UnitKind::Preacher, false) => training.preacher_mana,
        (UnitKind::Spy, false) => training.spy_mana,
        (UnitKind::Firewarrior, false) => training.firewarrior_mana,
        (UnitKind::Warrior, true) => training.computer_warrior_mana,
        (UnitKind::Preacher, true) => training.computer_preacher_mana,
        (UnitKind::Spy, true) => training.computer_spy_mana,
        (UnitKind::Firewarrior, true) => training.computer_firewarrior_mana,
        _ => 0,
    }
}

/// Mana to train one `kind` for a tribe that has `count` of them already.
pub fn train_cost(training: &Training, kind: UnitKind, count: usize, by: Controller) -> u16 {
    let band = training
        .bands
        .iter()
        .find(|&&(bound, _)| count <= bound)
        .map_or(training.top_band, |&(_, p)| p);
    (train_mana(training, kind, by) * band / 100).min(u16::MAX as u32) as u16
}

impl GameMap {
    /// Whether `u` is inside a building of its own that makes something else of it: its chained orders wait for the
    /// person made of it ("The trainee is replaced, not changed" [exe]).
    pub(crate) fn in_training(&self, u: &crate::unit::Unit) -> bool {
        u.inside
            .and_then(|i| self.building(i.building))
            .is_some_and(|b| {
                b.stage() == Stage::Built
                    && b.owner == u.owner
                    && trains(b.kind).is_some_and(|output| !gives_way(u.kind, output))
            })
    }

    /// Unit `i`, sent into the training unit `building`: it walks to the door; near it, it either goes straight in
    /// or joins the end of the queue (`tend_queues`), so the queue builds up in the order people arrive.
    pub(crate) fn join_queue(&mut self, i: usize, building: BuildingId) {
        if let Some(door) = self.building(building).map(Building::door) {
            self.units[i].go_enter(building, door);
        }
    }

    /// How many are inside the training unit `building`, and how many still walking in from its door.
    fn inside_and_entering(&self, building: BuildingId) -> (usize, usize) {
        let entering = self
            .units_inside(building)
            .filter(|u| matches!(u.action, Action::Entering { .. }))
            .count();
        (self.people_inside(building) - entering, entering)
    }

    /// Each training unit's queue ("The queue at the door" [exe]): those who left it dropped; anyone coming within
    /// `QUEUE_REACH` of the door joins the end when someone waits, is inside or walking in, else goes on to the door,
    /// where the first one there goes in (`GameMap::come_in`, the others to the back); everyone at its spot facing the
    /// one ahead; the head, at its spot, let in when nobody is inside and the gate is open, even while someone still
    /// walks in.
    pub(crate) fn tend_queues(&mut self) {
        for k in 0..self.buildings.len() {
            let id = self.buildings[k].id;
            let Some(output) = trains(self.buildings[k].kind) else {
                continue;
            };
            let units = &self.units;
            let index = |u: &UnitId| units.binary_search_by_key(u, |x| x.id).ok();
            let queuing = |u: &UnitId| {
                index(u).is_some_and(|i| {
                    matches!(units[i].action, Action::Queuing { building, .. } if building == id)
                        && units[i].is_alive()
                })
            };
            let walking_in =
                |u: &UnitId| index(u).is_some_and(|i| units[i].heading_into() == Some(id));
            let b = &mut self.buildings[k];
            b.queue.retain(queuing);
            b.admitted.retain(walking_in);
            b.admit_gate = b.admit_gate.saturating_sub(1);
            let (door, capacity, built) = (
                b.door(),
                b.kind.capacity() as usize,
                b.stage() == Stage::Built,
            );
            let arriving: Vec<usize> = (0..self.units.len())
                .filter(|&i| {
                    let u = &self.units[i];
                    u.heading_into() == Some(id)
                        && !self.buildings[k].admitted.contains(&u.id)
                        && crate::firebolt::in_reach((u.x, u.z), door, QUEUE_REACH)
                })
                .collect();
            let (inside, entering) = self.inside_and_entering(id);
            let busy = inside >= capacity || entering >= capacity;
            for i in arriving {
                let b = &mut self.buildings[k];
                if !built || busy || !b.queue.is_empty() {
                    b.queue.push(self.units[i].id);
                    self.units[i].queue_up(id);
                }
            }
            if !built {
                self.cancel_training(k);
                continue;
            }
            self.let_pass(k, output);
            let b = &mut self.buildings[k];
            b.queue_ranks = move_up(&b.queue_ranks, &b.queue);
            let ranks = b.queue_ranks.clone();
            let n = ranks.last().map_or(0, |r| r.rank as usize + 1);
            self.update_queue_spots(k, n);
            let spots = self.buildings[k].queue_spots[..n].to_vec();
            for r in ranks {
                let (u, rank) = (r.unit, r.rank as usize);
                let at = spots[rank];
                let ahead = if rank == 0 { door } else { spots[rank - 1] };
                if let Some(u) = self.unit_mut(u) {
                    u.queue_at(at);
                    if (u.x, u.z) == at {
                        u.face(ahead);
                    }
                }
            }
            let admit_gap = self.balance.ticks(self.balance.training.admit_gap) as u8;
            let waiting = |u: &UnitId| {
                self.unit(*u).is_some_and(
                    |u| matches!(u.action, Action::Queuing { at, .. } if at == (u.x, u.z)),
                )
            };
            let head = self.buildings[k].queue.first().copied().filter(waiting);
            let b = &mut self.buildings[k];
            if let Some(head) = head.filter(|_| inside < capacity && b.admit_gate == 0) {
                b.queue.remove(0);
                b.admitted.push(head);
                b.admit_gate = admit_gap;
                if let Some(i) = self.unit_index(head) {
                    self.units[i].go_enter(id, door);
                }
            }
        }
    }

    /// Training hut `k`, damaged: its queue ends where it stands, and whoever is inside comes out unchanged, but those
    /// repairing it (huts-and-training.md "Training huts" rule 7).
    fn cancel_training(&mut self, k: usize) {
        let b = &mut self.buildings[k];
        let (id, door) = (b.id, b.door());
        b.queue_ranks.clear();
        for u in std::mem::take(&mut b.queue) {
            if let Some(u) = self.unit_mut(u) {
                u.start(Order::Stop);
            }
        }
        if self.units_inside(id).any(|u| u.work.is_none()) {
            self.send_out(id, door, |u| u.work.is_none());
        }
    }

    /// Training hut `k`'s queue: someone standing at its spot already of the kind it makes swaps places with the one
    /// behind when that one is not, once every `LET_PASS_EVERY`.
    fn let_pass(&mut self, k: usize, output: UnitKind) {
        for r in (1..self.buildings[k].queue.len()).rev() {
            let (ahead, behind) = (self.buildings[k].queue[r - 1], self.buildings[k].queue[r]);
            let (Some(a), Some(b)) = (self.unit(ahead), self.unit(behind)) else {
                continue;
            };
            let there = matches!(a.action, Action::Queuing { at, .. } if at == (a.x, a.z));
            if LET_PASS_EVERY.fires(self.now, ahead.raw())
                && there
                && a.kind == output
                && b.kind != output
            {
                self.buildings[k].queue.swap(r - 1, r);
            }
        }
    }

    /// Training hut `k`'s occupant `trainee` trains nothing (`gives_way`): it is put out when someone queued would
    /// train, the queue reordered by `queue_after_giving_way`; it keeps its order to go in, so it queues again behind.
    fn give_way(&mut self, k: usize, output: UnitKind, trainee: UnitId) {
        let queue: Vec<(UnitId, UnitKind)> = self.buildings[k]
            .queue
            .iter()
            .filter_map(|&u| self.unit(u).map(|x| (u, x.kind)))
            .collect();
        let Some(order) = queue_after_giving_way(&queue, output) else {
            return;
        };
        let b = &mut self.buildings[k];
        let (id, door, site) = (b.id, b.door(), (b.x, b.z));
        b.queue = order;
        b.admit_gate = self.balance.ticks(self.balance.training.left_gap) as u8;
        self.send_out(id, door, |u| u.id == trainee);
        if let Some(u) = self.unit_mut(trainee) {
            u.enqueue(Order::Enter { site });
        }
    }

    /// The first `n` spots of `b`'s queue, kept on the building: extended from the last one found, all found again
    /// when the ground has changed since.
    pub(crate) fn update_queue_spots(&mut self, k: usize, n: usize) {
        use crate::path::Ground;
        let revision = self.ground().revision();
        if self.buildings[k].spots_on != Some(revision) {
            self.buildings[k].queue_spots.clear();
            self.buildings[k].spots_on = Some(revision);
        }
        let have = self.buildings[k].queue_spots.len();
        if have >= n {
            return;
        }
        let b = &self.buildings[k];
        let more = queue_spots_from(&self.ground(), b, &b.queue_spots, n);
        self.buildings[k].queue_spots.extend(more);
    }

    /// The first `n` spots of `b`'s queue, on the ground as it is now (`queue_spots_from`).
    pub fn queue_spots(&self, b: &Building, n: usize) -> Vec<(u16, u16)> {
        queue_spots_from(&self.ground(), b, &[], n)
    }

    /// Each built training unit: its cost set from its trainee, or cleared without one; with the store full, the
    /// trainee is replaced by a new person of its kind at the door, who walks to the nearest free spot.
    pub(crate) fn tend_training(&mut self) {
        let now = self.now;
        let training = self.balance.training;
        let left_gap = self.balance.ticks(training.left_gap) as u8;
        for k in 0..self.buildings.len() {
            let b = &self.buildings[k];
            let Some(output) = trains(b.kind).filter(|_| b.stage() == Stage::Built) else {
                continue;
            };
            let (id, owner, door) = (b.id, b.owner, b.door());
            let trainee = self.units_inside(id).next().map(|u| u.id);
            let count = self
                .units
                .iter()
                .filter(|u| u.owner == owner && u.kind == output && u.is_alive())
                .count();
            let Some(trainee) = trainee else {
                self.buildings[k].production.get_or_insert_default().cost = 0;
                continue;
            };
            if self
                .unit(trainee)
                .is_some_and(|u| gives_way(u.kind, output))
            {
                self.buildings[k].production.get_or_insert_default().cost = 0;
                if GIVE_WAY_EVERY.fires(now, 0) {
                    self.give_way(k, output, trainee);
                }
                continue;
            }
            let p = self.buildings[k].production.get_or_insert_default();
            if !p.is_active() || training.recost_every.fires(now, 0) {
                let by = owner
                    .tribe()
                    .map_or(Controller::Human, |t| self.tribes.controller(t));
                p.cost = train_cost(&training, output, count, by);
            }
            if p.stored < p.cost {
                continue;
            }
            let paid = std::mem::take(&mut p.stored);
            p.cost = 0;
            if let Some(t) = owner.tribe()
                && self.tribes.controller(t) == Controller::Computer
            {
                self.tribe_state[t.as_usize()]
                    .mana
                    .add(crate::mana::Mana(paid as u32));
            }
            let i = self.unit_index(trainee).unwrap();
            let gone = self.units.remove(i);
            self.buildings[k].admit_gate = left_gap;
            let taken = self.taken_spots(&[]);
            let spot = slots::free_spots_near(&self.ground(), slots::spot_of(door), &taken, 1)
                .first()
                .copied();
            let made = self.spawn(owner, output, (gone.x, gone.z));
            made.statuses.ghost = gone.statuses.ghost;
            made.inside = Some(Inside { building: id, door });
            made.take_chain_of(&gone);
            if made.queued().is_empty() {
                let (x, z) = spot.map_or(door, slots::spot_centre);
                made.start(Order::MoveTo { x, z });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tribes::{Owner, TribeId};
    use crate::unit::{Action, UnitId};

    #[test]
    fn the_cost_grows_with_the_band() {
        let training = crate::balance::Balance::ours().training;
        assert_eq!(
            train_cost(&training, UnitKind::Warrior, 0, Controller::Human),
            3500
        );
        assert_eq!(
            train_cost(&training, UnitKind::Warrior, 3, Controller::Human),
            3500
        );
        assert_eq!(
            train_cost(&training, UnitKind::Warrior, 4, Controller::Human),
            4375
        );
        assert_eq!(
            train_cost(&training, UnitKind::Firewarrior, 12, Controller::Human),
            7000
        );
        assert_eq!(
            train_cost(&training, UnitKind::Spy, 20, Controller::Human),
            8000
        );
        assert_eq!(
            train_cost(&training, UnitKind::Preacher, 21, Controller::Human),
            8750
        );
    }

    #[test]
    fn only_training_units_train() {
        assert_eq!(
            trains(BuildingKind::FirewarriorTraining),
            Some(UnitKind::Firewarrior)
        );
        assert_eq!(trains(BuildingKind::Hut { size: 1 }), None);
    }

    fn training_hut(map: &GameMap) -> usize {
        map.buildings
            .iter()
            .position(|b| {
                b.owner == Owner::Tribe(TribeId::Blue)
                    && b.kind == BuildingKind::WarriorTraining
                    && b.stage() == Stage::Built
                    && b.inside == 0
            })
            .unwrap()
    }

    fn send_brave(map: &mut GameMap, hut: usize) -> UnitId {
        let brave = map
            .units
            .iter()
            .find(|u| {
                u.owner == Owner::Tribe(TribeId::Blue)
                    && u.kind == UnitKind::Brave
                    && u.inside.is_none()
                    && u.campfire().is_none()
            })
            .unwrap()
            .id;
        for c in map.enter_orders(TribeId::Blue, &[brave], hut) {
            map.apply(&c);
        }
        let id = map.buildings[hut].id;
        (0..800).find(|_| {
            map.tick();
            map.units_inside(id).count() == 1
        });
        assert_eq!(
            map.units_inside(id).next().map(|u| u.id),
            Some(brave),
            "inside"
        );
        brave
    }

    #[test]
    fn a_specialist_gives_way_only_to_someone_who_would_train() {
        let (b, w, s) = (
            UnitId::from_raw(1),
            UnitId::from_raw(2),
            UnitId::from_raw(3),
        );
        let warrior = UnitKind::Warrior;
        assert_eq!(
            queue_after_giving_way(&[(b, UnitKind::Brave), (w, warrior)], warrior),
            Some(vec![b, w])
        );
        assert_eq!(
            queue_after_giving_way(
                &[(w, warrior), (s, UnitKind::Shaman), (b, UnitKind::Brave)],
                warrior
            ),
            Some(vec![b, w, s]),
            "the leading run goes to the back"
        );
        assert_eq!(queue_after_giving_way(&[(w, warrior)], warrior), None);
        assert_eq!(queue_after_giving_way(&[], warrior), None);
    }

    #[test]
    fn a_warrior_in_its_own_hut_trains_nothing_and_leaves_for_a_waiting_brave() {
        let mut map = GameMap::sandbox_buildings();
        let hut = training_hut(&map);
        let first = send_brave(&mut map, hut);
        map.unit_mut(first).unwrap().kind = UnitKind::Warrior;
        let id = map.buildings[hut].id;
        for _ in 0..20 {
            map.tick();
        }
        assert!(map.unit(first).is_some(), "trains nothing");
        assert_eq!(map.buildings[hut].production.map(|p| p.cost), Some(0));
        assert_eq!(map.units_inside(id).next().map(|u| u.id), Some(first));
        let brave = map
            .units
            .iter()
            .find(|u| {
                u.owner == Owner::Tribe(TribeId::Blue)
                    && u.kind == UnitKind::Brave
                    && u.inside.is_none()
                    && u.campfire().is_none()
            })
            .unwrap()
            .id;
        for c in map.enter_orders(TribeId::Blue, &[brave], hut) {
            map.apply(&c);
        }
        (0..1000)
            .find(|_| {
                map.tick();
                map.units_inside(id).next().map(|u| u.id) == Some(brave)
            })
            .expect("the warrior went out and the brave in");
        (0..100)
            .find(|_| {
                map.tick();
                map.buildings[hut].queue == [first]
            })
            .expect("the warrior queues again");
        (0..1000)
            .find(|_| {
                map.tick();
                let p = map.buildings[hut].production.as_mut().unwrap();
                p.stored = p.cost;
                map.units_inside(id).any(|u| u.id == first)
            })
            .expect("back in once the brave is trained");
        assert!(map.unit(brave).is_none(), "a warrior by then");
    }

    #[test]
    fn two_reaching_the_door_together_the_second_goes_to_the_back_of_the_queue() {
        let mut map = GameMap::sandbox_buildings();
        let hut = training_hut(&map);
        let (id, door) = (map.buildings[hut].id, map.buildings[hut].door());
        let [a, b] = [0, 1].map(|_| map.spawn(TribeId::Blue, UnitKind::Brave, door).id);
        for c in map.enter_orders(TribeId::Blue, &[a, b], hut) {
            map.apply(&c);
        }
        (0..10)
            .find(|_| {
                map.tick();
                map.units_inside(id).map(|u| u.id).eq([a]) && map.buildings[hut].queue == [b]
            })
            .expect("the first in, the second queued");
        assert!(map.buildings[hut].admitted.is_empty());
    }

    #[test]
    fn the_head_is_let_in_while_someone_still_walks_in_and_goes_to_the_back() {
        let mut map = GameMap::sandbox_buildings();
        let hut = training_hut(&map);
        let door = map.buildings[hut].door();
        let ids: Vec<UnitId> = (0..4)
            .map(|_| map.spawn(TribeId::Blue, UnitKind::Brave, door).id)
            .collect();
        for c in map.enter_orders(TribeId::Blue, &ids, hut) {
            map.apply(&c);
        }
        (0..10)
            .find(|_| {
                map.tick();
                map.buildings[hut].queue == ids[1..]
            })
            .expect("queued");
        let id = map.buildings[hut].id;
        // The first one held in the doorway, still walking in.
        let hold = |map: &mut GameMap| {
            let u = map.unit_mut(ids[0]).unwrap();
            (u.x, u.z) = door;
            u.action = Action::Entering {
                to: (door.0, door.1.wrapping_add(4096)),
            };
        };
        (0..60)
            .find(|_| {
                hold(&mut map);
                map.tick();
                map.buildings[hut].admitted == [ids[1]]
            })
            .expect("let in though the first is not inside yet");
        assert_eq!(map.inside_and_entering(id), (0, 1));
        (0..60)
            .find(|_| {
                hold(&mut map);
                map.tick();
                map.buildings[hut].queue.last() == Some(&ids[1])
            })
            .expect("behind the others");
    }

    #[test]
    fn a_computer_player_pays_its_own_cost_and_gets_it_back_once_trained() {
        let mut map = GameMap::sandbox_buildings();
        map.tribes = map.tribes.clone().with_ai_scripts([1, 0, 0, 0]);
        let hut = training_hut(&map);
        let brave = send_brave(&mut map, hut);
        map.tick();
        let cost = map.buildings[hut].production.unwrap().cost;
        assert_eq!(cost, map.balance.training.computer_warrior_mana as u16);
        map.buildings[hut].production.as_mut().unwrap().stored = cost;
        // Another hut training meanwhile takes its share of what is given back.
        let elsewhere = |map: &GameMap| -> u32 {
            map.buildings
                .iter()
                .enumerate()
                .filter(|&(k, b)| k != hut && b.owner == Owner::Tribe(TribeId::Blue))
                .filter_map(|(_, b)| b.production.map(|p| p.stored as u32))
                .sum()
        };
        let before = (map.tribe_state[0].mana.bank, elsewhere(&map));
        map.tick();
        assert!(map.unit(brave).is_none(), "trained");
        let after = (map.tribe_state[0].mana.bank, elsewhere(&map));
        assert!(
            after.0.0 + after.1 >= before.0.0 + before.1 + cost as u32,
            "all of it: {before:?} + {cost} -> {after:?}"
        );
    }

    #[test]
    fn a_brave_inside_comes_out_a_warrior_once_the_store_is_full() {
        let mut map = GameMap::sandbox_buildings();
        let hut = training_hut(&map);
        let warriors = map
            .units
            .iter()
            .filter(|u| u.owner == Owner::Tribe(TribeId::Blue) && u.kind == UnitKind::Warrior)
            .count();
        let brave = send_brave(&mut map, hut);
        map.tick();
        let p = map.buildings[hut].production.unwrap();
        assert_eq!(
            p.cost,
            train_cost(
                &map.balance.training,
                UnitKind::Warrior,
                warriors,
                Controller::Human
            )
        );
        map.buildings[hut].production.as_mut().unwrap().stored = p.cost - 1;
        (0..32)
            .find(|_| {
                map.tick();
                map.unit(brave).is_none()
            })
            .expect("trained after the next income");
        assert_eq!(
            map.buildings[hut].production.map(|p| (p.stored, p.cost)),
            Some((0, 0))
        );
        let made = map.units.last().unwrap();
        let building = map.buildings[hut].id;
        assert_eq!(
            (made.owner, made.kind, made.inside.map(|i| i.building)),
            (
                Owner::Tribe(TribeId::Blue),
                UnitKind::Warrior,
                Some(building)
            ),
            "made inside, where the brave was"
        );
        assert!(made.health.current() == made.health.max(), "full life");
        let id = made.id;
        (0..200)
            .find(|_| {
                map.tick();
                map.unit(id)
                    .is_some_and(|u| u.inside.is_none() && u.action == Action::Idle)
            })
            .expect("walks out by the door, then off it");
    }

    #[test]
    fn a_queue_moves_up_as_a_ripple_two_turns_per_rank() {
        let ids: Vec<UnitId> = (1..=4).map(UnitId::from_raw).collect();
        let mut ranks = move_up(&[], &ids);
        let at = |ranks: &[Rank]| ranks.iter().map(|r| r.rank).collect::<Vec<_>>();
        assert_eq!(at(&ranks), [0, 1, 2, 3]);
        let mut turns = Vec::new();
        for _ in 0..8 {
            ranks = move_up(&ranks, &ids[1..]);
            turns.push(at(&ranks));
        }
        assert_eq!(turns[1], [1, 2, 3], "nobody moves at once");
        assert_eq!(turns[2], [0, 2, 3]);
        assert_eq!(turns[4], [0, 1, 3]);
        assert_eq!(turns[6], [0, 1, 2]);
        let swapped = move_up(&ranks, &[ids[2], ids[1], ids[3], ids[0]]);
        assert_eq!(
            at(&swapped),
            [0, 1, 2, 3],
            "places swapped, one joining the end"
        );
        assert_eq!(swapped[0].unit, ids[2]);
    }

    #[test]
    fn a_trainee_keeps_its_chained_orders_for_the_warrior_it_becomes() {
        let mut map = GameMap::sandbox_buildings();
        let hut = training_hut(&map);
        let brave = send_brave(&mut map, hut);
        let (x, z) = map.buildings[hut].door();
        let to = (x.wrapping_add(3 * 512), z);
        map.apply(&crate::command::Command::QueueOrder {
            player: TribeId::Blue,
            unit: brave,
            order: Order::MoveTo { x: to.0, z: to.1 },
        });
        for _ in 0..40 {
            map.tick();
        }
        let training = map.unit(brave).unwrap();
        assert!(training.inside.is_some() && training.queued().len() == 1);
        let p = map.buildings[hut].production.as_mut().unwrap();
        p.stored = p.cost;
        map.tick();
        let made = map.units.last().unwrap().id;
        (0..300)
            .find(|_| {
                map.tick();
                let u = map.unit(made).unwrap();
                u.inside.is_none() && u.action == Action::Idle
            })
            .expect("out and there");
        let u = map.unit(made).unwrap();
        assert!(
            crate::firebolt::in_reach((u.x, u.z), to, 512),
            "{:?}",
            (u.x, u.z)
        );
    }

    #[test]
    fn a_damaged_hut_sends_its_trainee_out_and_ends_its_queue() {
        let mut map = GameMap::sandbox_buildings();
        let hut = training_hut(&map);
        let id = map.buildings[hut].id;
        let brave = send_brave(&mut map, hut);
        let next = map
            .units
            .iter()
            .find(|u| {
                u.owner == Owner::Tribe(TribeId::Blue)
                    && u.kind == UnitKind::Brave
                    && u.inside.is_none()
                    && u.campfire().is_none()
            })
            .unwrap()
            .id;
        for c in map.enter_orders(TribeId::Blue, &[next], hut) {
            map.apply(&c);
        }
        (0..800)
            .find(|_| {
                map.buildings[hut].production.as_mut().unwrap().stored = 0;
                map.tick();
                map.buildings[hut].queue == [next]
            })
            .expect("queued");
        map.buildings[hut].used -= 1;
        map.tick();
        assert!(map.buildings[hut].queue.is_empty());
        assert!(!matches!(
            map.unit(next).unwrap().action,
            Action::Queuing { .. }
        ));
        (0..200)
            .find(|_| {
                map.tick();
                map.unit(brave)
                    .unwrap()
                    .inside
                    .is_none_or(|i| i.building != id)
                    || map.unit(brave).unwrap().work == Some(id)
            })
            .expect("out, still a brave");
        assert_eq!(map.unit(brave).unwrap().kind, UnitKind::Brave);
    }

    #[test]
    fn a_trainee_ordered_out_leaves_unchanged_and_the_store_goes_back() {
        let mut map = GameMap::sandbox_buildings();
        let hut = training_hut(&map);
        let brave = send_brave(&mut map, hut);
        map.tick();
        map.buildings[hut].production.as_mut().unwrap().stored = 250;
        let (x, z) = map.buildings[hut].door();
        map.apply(&crate::command::Command::OrderUnit {
            player: TribeId::Blue,
            unit: brave,
            order: Order::MoveTo {
                x: x.wrapping_add(2048),
                z,
            },
        });
        (0..300)
            .find(|_| {
                map.tick();
                map.buildings[hut].production.unwrap().stored == 0
            })
            .expect("given back");
        assert_eq!(map.unit(brave).unwrap().kind, UnitKind::Brave);
        assert_eq!(map.buildings[hut].production.unwrap().cost, 0);
    }

    #[test]
    fn the_queue_goes_round_the_walls_from_the_door_then_further_out() {
        let b = Building::new(
            BuildingKind::WarriorTraining,
            TribeId::Blue,
            64 * 512,
            64 * 512,
            0,
        );
        assert_ne!(queue_spot(&b, 0), b.door(), "the doorway stays free");
        assert!(
            crate::map::torus_dist2(queue_spot(&b, 0), b.door()) <= (QUEUE_STEP as i64).pow(2),
            "the head waits beside it"
        );
        let f = b.kind.footprint();
        let lap = (4 * (f.half.0 + DOOR_GAP + f.half.1 + DOOR_GAP) / QUEUE_STEP) as usize;
        for rank in 0..lap - 1 {
            assert!(
                b.covers(queue_spot(&b, rank), DOOR_GAP)
                    && !b.covers(queue_spot(&b, rank), DOOR_GAP - 1),
                "rank {rank} hugs the walls"
            );
        }
        let next = queue_spot(&b, lap - 1);
        assert!(
            !b.covers(next, DOOR_GAP) && b.covers(next, DOOR_GAP + QUEUE_ROW),
            "the second lap a row further out"
        );
        let one = |r| crate::map::torus_dist2(queue_spot(&b, r), queue_spot(&b, r + 1));
        assert!(
            (0..lap - 2).all(|r| one(r) <= (QUEUE_STEP as i64).pow(2)),
            "a quarter cell apart"
        );
    }

    #[test]
    fn braves_sent_together_queue_round_it_and_go_in_one_after_the_other() {
        let mut map = GameMap::sandbox_buildings();
        let hut = training_hut(&map);
        let id = map.buildings[hut].id;
        let braves: Vec<UnitId> = map
            .units
            .iter()
            .filter(|u| {
                u.owner == Owner::Tribe(TribeId::Blue)
                    && u.kind == UnitKind::Brave
                    && u.inside.is_none()
                    && u.campfire().is_none()
            })
            .take(4)
            .map(|u| u.id)
            .collect();
        for c in map.enter_orders(TribeId::Blue, &braves, hut) {
            map.apply(&c);
        }
        (0..600)
            .find(|_| {
                map.tick();
                map.buildings[hut].queue.len() == 3
            })
            .expect("one goes straight in, the others queue as they reach the door");
        let queued = map.buildings[hut].queue.clone();
        (0..400).find(|_| {
            map.tick();
            queued.iter().all(|&u| matches!(map.unit(u).unwrap().action, Action::Queuing { at, .. } if at == (map.unit(u).unwrap().x, map.unit(u).unwrap().z)))
        })
        .expect("at their spots");
        let b = &map.buildings[hut];
        assert!(
            queued
                .iter()
                .enumerate()
                .all(|(r, &u)| map.unit(u).map(|u| (u.x, u.z)) == Some(queue_spot(b, r))),
            "in arrival order round the walls"
        );
        map.tick();
        let b = &map.buildings[hut];
        for (r, &u) in queued.iter().enumerate() {
            let ahead = if r == 0 {
                b.door()
            } else {
                queue_spot(b, r - 1)
            };
            let u = map.unit(u).unwrap();
            let (dx, dz) = (
                crate::unit::torus_delta(u.x, ahead.0),
                crate::unit::torus_delta(u.z, ahead.1),
            );
            assert_eq!(
                u.facing,
                crate::unit::octant(dx, dz),
                "rank {r} faces the one ahead"
            );
        }
        let leaving = queued[0];
        map.apply(&crate::command::Command::OrderUnit {
            player: TribeId::Blue,
            unit: leaving,
            order: Order::Stop,
        });
        map.tick();
        assert_eq!(
            map.buildings[hut].queue,
            queued[1..],
            "one ordered off leaves, the others move up"
        );
        (0..600)
            .find(|_| {
                map.tick();
                map.units_inside(id).any(|u| u.action == Action::Idle)
            })
            .expect("the first one inside, training");
        let inside = map.units_inside(id).next().map(|u| u.id).unwrap();
        let (x, z) = map.buildings[hut].door();
        map.apply(&crate::command::Command::OrderUnit {
            player: TribeId::Blue,
            unit: inside,
            order: Order::MoveTo {
                x: x.wrapping_add(2048),
                z,
            },
        });
        let walked_in = (0..300).find(|_| {
            map.tick();
            map.units_inside(id).any(|u| u.id == queued[1])
        });
        assert!(walked_in.is_some(), "the head goes in once there is room");
    }

    #[test]
    fn a_crowd_queues_round_a_hut_hemmed_in_by_others_each_on_a_walkable_spot_of_its_own() {
        use crate::path::Ground;
        let mut map = GameMap::sandbox_buildings();
        let hut = map
            .buildings
            .iter()
            .position(|b| {
                b.owner == Owner::Tribe(TribeId::Blue) && b.kind == BuildingKind::WarriorTraining
            })
            .unwrap();
        let braves: Vec<UnitId> = map
            .units
            .iter()
            .filter(|u| {
                u.owner == Owner::Tribe(TribeId::Blue)
                    && u.kind == UnitKind::Brave
                    && u.inside.is_none()
                    && u.campfire().is_none()
            })
            .map(|u| u.id)
            .collect();
        for c in map.enter_orders(TribeId::Blue, &braves, hut) {
            map.apply(&c);
        }
        (0..1500).for_each(|_| _ = map.tick());
        for _ in 0..300 {
            map.buildings[hut].admit_gate = 16; // nobody let in: the ripple reaches the end
            map.tick();
        }
        let b = &map.buildings[hut];
        assert!(b.queue.len() > 60, "a long queue: {}", b.queue.len());
        let spots = map.queue_spots(b, b.queue.len());
        let ground = map.ground();
        assert!(
            spots.iter().all(|&p| ground.passable(
                crate::path::Mobility::Walk,
                slots::spot_cell(slots::spot_of(p))
            )),
            "never on another building"
        );
        assert_eq!(
            spots
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            spots.len(),
            "each its own"
        );
        assert!(
            b.queue
                .iter()
                .zip(&spots)
                .all(|(&u, &s)| map.unit(u).map(|u| (u.x, u.z)) == Some(s)),
            "everyone got there"
        );
    }
}
