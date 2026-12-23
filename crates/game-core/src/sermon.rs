//! Sermons (docs/specs/combat.md "Sermon"): a preacher sits the enemies it sees down and preaches to them; now and
//! then one of them joins the preacher's tribe. Not a coordinator (docs/specs/coordinators.md): the original keeps
//! no backing object for preaching either, just a sub-state on the preacher and a resist timer carried directly on
//! the listener itself ("Preacher conversion" [exe]) - here, `Action::Listening` on the listener.

use crate::event::WorldEvent;
use crate::headcount::MAX_POPULATION;
use crate::map::{GameMap, Lcg};
use crate::time::{Countdown, Tick, Ticks};
use crate::tribes::TribeId;
use crate::unit::{Action, Target, Unit, UnitId, UnitKind};

/// Sitting down to listen: the sit-down animation's 6 frames, one turn each ("Combat" [exe]: one turn per frame).
pub const SIT_TICKS: Ticks = Ticks::new(6);
/// Who may listen ("Sermon and wildmen timings" [exe]): never a wildman, preacher, shaman or angel.
pub const LISTENERS: [UnitKind; 4] = [
    UnitKind::Brave,
    UnitKind::Warrior,
    UnitKind::Spy,
    UnitKind::Firewarrior,
];
/// The side of the square (cells) a preacher in a drum tower preaches over, round the tower's door cell ("Sermon and
/// wildmen timings" [exe]: 5 x 5 from inside a building, on its door cell; 3 x 3, its look square, otherwise).
pub const TOWER_SQUARE: u8 = 5;
/// How far from the preacher a convert walks off to (world units), and in how many directions ("Sermon and wildmen
/// timings" [exe]: 1280, one of 64).
pub const WALK_OFF: i32 = 1280;
pub const WALK_OFF_DIRECTIONS: u32 = 64;
/// The conversion's flash rides on the convert this many turns ("Sermon and wildmen timings" [exe]: 7/0x3A).
pub const FLASH: Ticks = Ticks::new(8);

/// A round of preaching: the book raised (anim 20) then held across the chest (21) up to this many turns; then the
/// listeners are released if another order waits, else a new round starts ("Sermon and wildmen timings" [exe]).
pub const ROUND: Ticks = Ticks::new(840);
/// A preacher gestures (anim 22 or 23, 50/50) on every `GESTURE_EVERY`th turn of its round, 1 time in 2, with its
/// voice when it has listeners ("Sermon and wildmen timings" [exe]).
pub const GESTURE_EVERY: u32 = 16;
/// A sermon with no listener left ends once past this many turns ("Sermon and wildmen timings" [exe]).
pub const EMPTY_END: u8 = 32;
/// With more listeners than this the preacher sweeps round them, every `GESTURE_EVERY` turns a slow turn or a snap
/// turn; with this many or fewer it faces the first ("Sermon and wildmen timings" [exe]).
pub const SWEEP_OVER: usize = 4;
/// A slow turn takes this many turns ("Sermon and wildmen timings" [exe]), one eighth of a turn every
/// `SLOW_STEP` (ours: the facing is an octant, at most 4 away, so 4 steps of 10).
pub const SLOW_TURN: u32 = 40;
pub const SLOW_STEP: u32 = SLOW_TURN / 4;

/// A preacher's gesture with its free arm while it holds the book.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Gesture {
    /// Anim 22.
    First,
    /// Anim 23.
    Second,
}

/// A preaching preacher's own state (`Action::Preaching`): its round, its last gesture, its sweep. The original keeps
/// these as the preacher's sub-state (rev/preach.md "Sermon and wildmen timings").
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Pulpit {
    /// When the current round started: the book raised then, held after.
    pub round: Tick,
    /// Turns in a row with no listener.
    pub empty: u8,
    /// The last gesture and when it started (the client plays it out from there), and whether it was voiced (it
    /// had listeners).
    pub gesture: Option<(Gesture, Tick, bool)>,
    /// The listener faced last, when sweeping (an index into its listeners by id order).
    pub faced: u8,
    /// A slow turn under way: the octant it turns to.
    pub turning_to: Option<u8>,
}

impl Pulpit {
    pub fn new(now: Tick) -> Self {
        Pulpit {
            round: now,
            empty: 0,
            gesture: None,
            faced: 0,
            turning_to: None,
        }
    }

    /// Turns since its round started.
    pub fn into_round(&self, now: Tick) -> u32 {
        now.since(self.round).max(0) as u32
    }
}

/// One eighth of a turn from `facing` towards `to`, the short way.
pub fn turn_step(facing: u8, to: u8) -> u8 {
    let d = (to as i32 - facing as i32).rem_euclid(8);
    match d {
        0 => facing,
        1..=4 => (facing + 1) % 8,
        _ => (facing + 7) % 8,
    }
}

/// `base` turns, give or take a sixteenth of them ("Preacher conversion" [exe]).
pub fn jittered(base: u32, rng: &mut Lcg) -> Countdown {
    let spread = base / 16;
    Countdown::new(Ticks::new(
        base - spread + rng.next_u32() % (2 * spread + 1),
    ))
}

/// Whether `preacher` may preach to `target` ("Preacher conversion", "Sermon and wildmen timings" [exe]; who is spared
/// [game]): an enemy brave, warrior, spy or firewarrior (`LISTENERS`), alive, on the ground in the open (never aboard
/// a vehicle or inside), not already listening to a sermon, and not taken by anything else already.
pub fn may_preach(preacher: &Unit, target: &Unit) -> bool {
    preacher.kind == UnitKind::Preacher
        && LISTENERS.contains(&target.kind)
        && preacher.owner != target.owner
        && target.is_alive()
        && target.in_the_open()
        && !target.thrown()
        && !matches!(target.action, Action::Listening { .. })
        && target.action.link().is_none()
}

/// Whether `u` stands preaching.
fn preaching(u: &Unit) -> bool {
    matches!(u.action, Action::Preaching(_))
}

/// Where a convert walks off to: `WALK_OFF` from the preacher at `from`, in direction `k` of `WALK_OFF_DIRECTIONS`.
pub fn walk_off_point(from: (u16, u16), k: u32) -> (u16, u16) {
    use crate::angle::{ONE, TURN, cos, sin};
    let a = k % WALK_OFF_DIRECTIONS * (TURN / WALK_OFF_DIRECTIONS);
    let (dx, dz) = (cos(a) * WALK_OFF / ONE, sin(a) * WALK_OFF / ONE);
    (
        from.0.wrapping_add(dx as u16),
        from.1.wrapping_add(dz as u16),
    )
}

impl GameMap {
    /// Preachers start sermons: on their look turn, every enemy they may preach to within their look square sits down
    /// to listen [guess: what starts a sermon is not traced]. Unlike anyone else's own look, walking on any order does
    /// not blind it to this [game]: its conversion look is not a melee scan, so it keeps working while it is on its
    /// way somewhere, not only once it arrives. One ordered to preach checks its one target every turn, not gated by
    /// the look rhythm: the gap it still has to close can otherwise vanish into the target's own melee reach before
    /// the preacher's next look turn [game]. A preacher with no listener left stands idle again.
    pub(crate) fn start_sermons(&mut self) {
        self.tend_preachers();
        let now = self.now;
        let size = self.terrain.size() as i32;
        for i in 0..self.units.len() {
            let p = &self.units[i];
            let tower = p
                .inside
                .filter(|_| p.aboard.is_none() && self.in_tower(p))
                .map(|inside| inside.door);
            if p.kind != UnitKind::Preacher
                || !p.is_alive()
                || (!p.in_the_open() && tower.is_none())
            {
                continue;
            }
            // The scan runs whatever the preacher was told to do (idle, walking, ordered to attack anyone or
            // anything) and takes over from it: every sermon starts from it ("Preacher conversion" [exe]: kind 32,
            // "preach here", issued by the preacher's own scan, never by a player's order). Fighting, thrown,
            // working or listening it does not look.
            let free = matches!(
                p.action,
                Action::Idle
                    | Action::Holding { .. }
                    | Action::Walking { .. }
                    | Action::Stranded { .. }
                    | Action::Attacking { .. }
                    | Action::Preaching(_)
            );
            if !free {
                continue;
            }
            let cells: Vec<(i32, i32)> = match tower {
                Some(door) => crate::spotting::square(
                    (crate::unit::cell_of(door.0), crate::unit::cell_of(door.1)),
                    TOWER_SQUARE,
                    size,
                )
                .collect(),
                None => crate::spotting::square(p.cell(), p.kind.stats().sight, size).collect(),
            };
            // Ordered at someone it may preach to, it looks every turn once that one is in its square, not only on
            // its look turn: the gap can otherwise close into the target's own melee reach first [game].
            let ordered_in_reach = match p.action {
                Action::Attacking {
                    target: Target::Unit(t),
                    ..
                } => self
                    .unit(t)
                    .is_some_and(|t| may_preach(p, t) && cells.contains(&t.cell())),
                _ => false,
            };
            // In the tutorial preachers look every turn (rev/levels.md "Campaign progress and the tutorial flag").
            if !ordered_in_reach && !self.tutorial && !p.kind.stats().look_every.fires(now, 0) {
                continue;
            }
            let listeners: Vec<usize> = (0..self.units.len())
                .filter(|&j| {
                    cells.contains(&self.units[j].cell())
                        && may_preach(p, &self.units[j])
                        && !self.tribes.allied(p.owner, self.units[j].owner)
                        && !self.units[j].fools(p.owner)
                })
                .collect();
            if listeners.is_empty() {
                continue;
            }
            self.begin_sermon(i, &listeners);
        }
    }

    /// Every preaching preacher's turn ("Sermon and wildmen timings" [exe]): with no listener for more than
    /// `EMPTY_END` turns it stops; a round over (`ROUND`), it stops if another order waits (its listeners then freed,
    /// `tend_sermons`) or starts another; every `GESTURE_EVERY`th turn of a round, a gesture 1 time in 2, and with
    /// more than `SWEEP_OVER` listeners a turn to the next one, slow or snapped (50/50), else facing the first.
    fn tend_preachers(&mut self) {
        let now = self.now;
        for i in 0..self.units.len() {
            let Action::Preaching(mut pulpit) = self.units[i].action else {
                continue;
            };
            let id = self.units[i].id;
            let listeners: Vec<(u16, u16)> = self
                .units
                .iter()
                .filter(
                    |u| matches!(u.action, Action::Listening { preacher, .. } if preacher == id),
                )
                .map(|u| (u.x, u.z))
                .collect();
            if listeners.is_empty() {
                pulpit.empty = pulpit.empty.saturating_add(1);
                if pulpit.empty > EMPTY_END {
                    self.units[i].action = Action::Idle;
                    continue;
                }
            } else {
                pulpit.empty = 0;
            }
            if pulpit.into_round(now) >= ROUND.get() {
                if !self.units[i].queued().is_empty() {
                    self.units[i].action = Action::Idle;
                    continue;
                }
                pulpit = Pulpit {
                    round: now,
                    gesture: None,
                    ..pulpit
                };
            }
            let t = pulpit.into_round(now);
            if let Some(to) = pulpit.turning_to {
                let u = &mut self.units[i];
                if t.is_multiple_of(SLOW_STEP) {
                    u.facing = turn_step(u.facing, to);
                }
                if u.facing == to {
                    pulpit.turning_to = None;
                }
            }
            if t > 0 && t.is_multiple_of(GESTURE_EVERY) {
                if self.rng.next_u32().is_multiple_of(2) {
                    let gesture = if self.rng.next_u32().is_multiple_of(2) {
                        Gesture::First
                    } else {
                        Gesture::Second
                    };
                    pulpit.gesture = Some((gesture, now, !listeners.is_empty()));
                }
                if listeners.len() > SWEEP_OVER {
                    pulpit.faced = ((pulpit.faced as usize + 1) % listeners.len()) as u8;
                    let at = listeners[pulpit.faced as usize];
                    let u = &self.units[i];
                    let to = crate::unit::octant(
                        crate::unit::torus_delta(u.x, at.0),
                        crate::unit::torus_delta(u.z, at.1),
                    );
                    if self.rng.next_u32().is_multiple_of(2) {
                        self.units[i].facing = to;
                        pulpit.turning_to = None;
                    } else {
                        pulpit.turning_to = Some(to);
                    }
                } else if let Some(&first) = listeners.first() {
                    (pulpit.faced, pulpit.turning_to) = (0, None);
                    self.units[i].face(first);
                }
            }
            self.units[i].action = Action::Preaching(pulpit);
        }
    }

    /// Preacher `i` starts preaching: `listeners` sit down at once, it faces the first.
    fn begin_sermon(&mut self, i: usize, listeners: &[usize]) {
        let p = &self.units[i];
        let at = (p.x, p.z);
        let preacher = p.id;
        let first = (self.units[listeners[0]].x, self.units[listeners[0]].z);
        // A preacher in a tower preaches from its door cell: listeners face that.
        let at = p.inside.map_or(at, |inside| inside.door);
        let freq = self.balance.ticks(self.balance.sermons.conv_freq);
        let first_check = if self.tutorial { freq } else { freq / 2 };
        for &j in listeners {
            let left = jittered(first_check, &mut self.rng);
            self.sit_down(j, preacher, left, at);
        }
        let now = self.now;
        let p = &mut self.units[i];
        p.show_itself();
        if !preaching(p) {
            p.face(first);
        }
        p.join_preaching(now);
    }

    /// Unit `j` sits down to listen to `preacher` (its place): a brave puts down the wood it carries [game].
    fn sit_down(&mut self, j: usize, preacher: UnitId, left: Countdown, at: (u16, u16)) {
        let (spot, struck) = ((self.units[j].x, self.units[j].z), self.units[j].owner);
        if struck == crate::tribes::TribeId::Blue
            && let Some(by) = self.unit(preacher).map(|p| p.owner)
        {
            self.alert_battle(crate::message::MessageKind::PreachAlert, spot, struck, by);
        }
        let u = &mut self.units[j];
        if u.carrying > 0 {
            u.carrying = 0;
            self.wood.push(crate::wood::WoodPiece::new(u.x, u.z));
        }
        let u = &mut self.units[j];
        u.face(at);
        u.join(Action::Listening {
            preacher,
            sitting: Countdown::new(SIT_TICKS),
            left,
            attempts: 0,
        });
    }

    /// Every listener's turn ("Preacher conversion" [exe]): the preacher gone, dead or no longer enemy frees it; the
    /// preacher thrown or fighting ends its sermon and sends it straight after the preacher (`WorldEvent::StrikeBack`);
    /// no longer preaching (an order took it) frees it quietly; otherwise its clock ticks down to another conversion
    /// roll once it reaches zero, 1 in `PREACHEE_CONV_CHANCE` (`Balance::sermons`; always in the tutorial), gated on `MAX_POPULATION` unless the preacher's tribe has
    /// `GIVE_UP_AND_SULK` on (ai-scripts.md, rev/preach.md "Preacher conversion": its confirmed force-success
    /// switch bypasses this same cap) - a miss reschedules it.
    pub(crate) fn tend_sermons(&mut self) -> Vec<WorldEvent> {
        let mut events = Vec::new();
        for i in 0..self.units.len() {
            let Action::Listening {
                preacher,
                sitting,
                mut left,
                attempts,
            } = self.units[i].action
            else {
                continue;
            };
            let (l, owner) = (self.units[i].id, self.units[i].owner);
            let Some(p) = self.unit(preacher) else {
                self.units[i].action = Action::Idle;
                continue;
            };
            let (p_alive, p_owner, p_thrown, p_fighting, p_preaching) = (
                p.is_alive(),
                p.owner,
                p.thrown(),
                matches!(p.action, Action::Challenge { .. } | Action::Melee { .. }),
                preaching(p),
            );
            if !p_alive || p_owner == owner {
                self.units[i].action = Action::Idle;
                continue;
            }
            if p_thrown || p_fighting {
                self.units[i].action = Action::Idle;
                events.push(WorldEvent::StrikeBack {
                    unit: l,
                    at: preacher,
                });
                continue;
            }
            if !p_preaching {
                self.units[i].action = Action::Idle;
                continue;
            }
            if !left.tick() {
                self.units[i].action = Action::Listening {
                    preacher,
                    sitting,
                    left,
                    attempts,
                };
                continue;
            }
            let sermons = self.balance.sermons;
            if let Some(p_owner) = p_owner.tribe()
                && (self.tutorial || self.rng.next_u32() % sermons.conv_chance == 1)
                && (self.housing(p_owner).population < MAX_POPULATION
                    || self.ai_give_up_and_sulk(p_owner))
            {
                // The convert, new in the preacher's tribe, walks off from it ("Sermon and wildmen timings" [exe]).
                let from = self
                    .unit(preacher)
                    .map(|p| p.inside.map_or((p.x, p.z), |inside| inside.door))
                    .expect("checked");
                let to = walk_off_point(from, self.rng.next_u32());
                let brisk = self.units[i].speed / 4;
                let brisk = (self.rng.next_u32() % (brisk as u32 + 1)) as u8;
                events.push(WorldEvent::ChangeOwner {
                    unit: l,
                    tribe: p_owner,
                });
                events.push(WorldEvent::WalkOff { unit: l, to, brisk });
                continue;
            }
            self.units[i].action = Action::Listening {
                preacher,
                sitting,
                left: jittered(self.balance.ticks(sermons.conv_freq), &mut self.rng),
                attempts: attempts + 1,
            };
        }
        events
    }

    /// The unit `unit` joins `tribe` (`WorldEvent::ChangeOwner`): as the original's new person in its place, it keeps
    /// its kind and place and starts afresh (`Unit::change_owner`). A ghost can't be converted (docs/plans/ghost.md):
    /// destroyed outright instead.
    pub(crate) fn change_owner(&mut self, unit: UnitId, tribe: TribeId) {
        if self
            .unit(unit)
            .is_some_and(|u| u.is_alive() && u.statuses.ghost)
        {
            self.destroy_ghost(unit);
        } else if let Some(i) = self.unit_index(unit).filter(|&i| self.units[i].is_alive()) {
            if self.units[i].kind == UnitKind::Wildman {
                self.units[i].converted = Some(self.now);
            }
            self.units[i].change_owner(tribe);
            // The original makes a new person of the convert: its life rolled like any newborn's.
            self.units[i].health = self.birth_life(self.units[i].kind);
            self.units[i].speed = self.balance.speeds.of(self.units[i].kind);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::Id;
    use crate::tribes::Owner;

    /// A preacher of tribe 0, and `kinds` of tribe 1 one cell east of it, in a corner of the island away from the
    /// sandbox's people.
    fn sermon_scene(kinds: &[UnitKind]) -> (GameMap, UnitId, Vec<UnitId>) {
        let mut map = GameMap::sandbox_units().seeded(11);
        let s = map.shaman_of(TribeId::Blue).unwrap();
        let at = (s.x.wrapping_add(1024), s.z.wrapping_sub(15 * 512));
        let p = map.spawn(TribeId::Blue, UnitKind::Preacher, at).id;
        let others = kinds
            .iter()
            .enumerate()
            .map(|(k, &kind)| {
                map.spawn(
                    TribeId::Red,
                    kind,
                    (at.0.wrapping_add(512), at.1.wrapping_add(100 * k as u16)),
                )
                .id
            })
            .collect();
        (map, p, others)
    }

    fn listening(map: &GameMap, u: UnitId) -> bool {
        matches!(
            map.unit(u).map(|u| u.action),
            Some(Action::Listening { .. })
        )
    }

    fn until(map: &mut GameMap, turns: u32, done: impl Fn(&GameMap) -> bool) -> Option<u32> {
        (1..=turns).find(|_| {
            map.tick();
            done(map)
        })
    }

    #[test]
    fn change_owner_uses_the_live_balances_own_life_for_a_wildman_turned_brave() {
        let mut map = GameMap::sandbox_units().seeded(11);
        map.balance.units.brave = 400;
        let wildman = map
            .spawn(Owner::Wild, UnitKind::Wildman, (10 * 512, 10 * 512))
            .id;
        map.change_owner(wildman, TribeId::Blue);
        let u = map.unit(wildman).unwrap();
        assert!(
            u.kind == UnitKind::Brave && (300..400).contains(&u.health.max()) && u.health.is_full(),
            "a new brave's rolled life, not the compiled-in 1000: {:?}",
            u.health
        );
    }

    #[test]
    fn a_ghost_is_destroyed_outright_instead_of_converted() {
        let mut map = GameMap::sandbox_units().seeded(11);
        let ghost = map
            .spawn(TribeId::Red, UnitKind::Brave, (10 * 512, 10 * 512))
            .id;
        map.unit_mut(ghost).unwrap().statuses.ghost = true;
        map.change_owner(ghost, TribeId::Blue);
        assert!(
            map.unit(ghost).is_none(),
            "gone outright, never changed hands"
        );
    }

    #[test]
    fn checks_every_200_turns_give_or_take_a_sixteenth() {
        let mut rng = Lcg(3);
        for _ in 0..50 {
            let left = jittered(200, &mut rng).left().get();
            assert!((188..=212).contains(&left), "{left}");
        }
    }

    #[test]
    fn in_the_tutorial_each_listener_converts_on_its_first_full_length_check() {
        let (mut map, _, others) = sermon_scene(&[UnitKind::Warrior, UnitKind::Brave]);
        map.tutorial = true;
        until(&mut map, 4, |m| others.iter().all(|&w| listening(m, w))).expect("sat down");
        let took = until(&mut map, 400, |m| {
            others.iter().all(|&w| {
                m.unit(w)
                    .is_some_and(|u| u.owner == Owner::Tribe(TribeId::Blue))
            })
        })
        .expect("converted");
        assert!(
            (185..=215).contains(&took),
            "the full 200 give or take a sixteenth, never a miss: {took}"
        );
    }

    #[test]
    fn an_enemy_in_sight_sits_down_and_joins_the_preachers_tribe_in_the_end() {
        let (mut map, p, others) = sermon_scene(&[UnitKind::Warrior]);
        let w = others[0];
        until(&mut map, 4, |m| listening(m, w)).expect("sat down");
        assert!(preaching(map.unit(p).unwrap()));
        map.damage(w, 300, crate::effect::DamageKind::Melee, None);
        let took = until(&mut map, 20_000, |m| {
            m.unit(w)
                .is_some_and(|u| u.owner == Owner::Tribe(TribeId::Blue))
        })
        .expect("converted");
        assert!(took >= 100 - 100 / 16, "not before the first check");
        let u = map.unit(w).unwrap();
        assert_eq!(
            (u.kind, u.health.is_full()),
            (UnitKind::Warrior, true),
            "a warrior still, as new"
        );
        assert!(
            matches!(u.action, Action::Walking { .. }),
            "walking off from the preacher: {:?}",
            u.action
        );
        assert_eq!(u.converted, Some(map.now), "its flash starts");
    }

    #[test]
    fn braves_warriors_spies_and_firewarriors_listen_nobody_else() {
        let preacher = Unit::new(Id::from_raw(1), TribeId::Blue, UnitKind::Preacher, (0, 0));
        let listens = |kind| {
            may_preach(
                &preacher,
                &Unit::new(Id::from_raw(2), TribeId::Red, kind, (512, 0)),
            )
        };
        let all = [
            UnitKind::Shaman,
            UnitKind::Brave,
            UnitKind::Warrior,
            UnitKind::Preacher,
            UnitKind::Spy,
            UnitKind::Firewarrior,
            UnitKind::Wildman,
            UnitKind::AngelOfDeath,
        ];
        assert_eq!(
            all.into_iter().filter(|&k| listens(k)).collect::<Vec<_>>(),
            LISTENERS
        );
        assert!(
            !may_preach(
                &preacher,
                &Unit::new(Id::from_raw(2), TribeId::Blue, UnitKind::Brave, (512, 0))
            ),
            "not its own tribe"
        );
    }

    #[test]
    fn a_convert_walks_off_1280_from_the_preacher_in_one_of_64_directions() {
        let from = (10_000, 20_000);
        let points: Vec<(u16, u16)> = (0..WALK_OFF_DIRECTIONS)
            .map(|k| walk_off_point(from, k))
            .collect();
        for &(x, z) in &points {
            let d = (((x as i32 - from.0 as i32).pow(2) + (z as i32 - from.1 as i32).pow(2))
                as f64)
                .sqrt();
            assert!((d - WALK_OFF as f64).abs() < 4.0, "{d}");
        }
        let mut distinct = points.clone();
        distinct.sort_unstable();
        distinct.dedup();
        assert_eq!(distinct.len(), 64);
        assert_eq!(walk_off_point(from, 64), points[0], "wraps");
        assert_eq!(
            walk_off_point((65_000, 100), 0),
            (65_000u16.wrapping_add(1280), 100),
            "across the map's edge"
        );
    }

    #[test]
    fn from_a_drum_tower_it_preaches_over_5_by_5_round_its_door() {
        let mut map = GameMap::sandbox_units().seeded(11);
        let s = map.shaman_of(TribeId::Blue).unwrap();
        let at = (s.x.wrapping_add(1024), s.z.wrapping_sub(15 * 512));
        let p = map.spawn(TribeId::Blue, UnitKind::Preacher, at).id;
        let tower = map.add_building(crate::building::Building::new(
            crate::building::BuildingKind::DrumTower,
            TribeId::Blue,
            at.0.wrapping_sub(256),
            at.1.wrapping_sub(256),
            0,
        ));
        let door = map.building(tower).unwrap().door();
        map.unit_mut(p).unwrap().inside = Some(crate::unit::Inside {
            building: tower,
            door,
        });
        let centre = |c: u16| (c / 512) * 512 + 256;
        let (dx, dz) = (centre(door.0), centre(door.1));
        let near = map
            .spawn(
                TribeId::Red,
                UnitKind::Brave,
                (dx.wrapping_add(2 * 512), dz.wrapping_sub(2 * 512)),
            )
            .id;
        let far = map
            .spawn(
                TribeId::Red,
                UnitKind::Brave,
                (dx.wrapping_add(3 * 512), dz),
            )
            .id;
        until(&mut map, 4, |m| listening(m, near)).expect("two cells from the door: sits down");
        assert!(!listening(&map, far), "three cells off: out of the square");
        let u = map.unit(p).unwrap();
        assert_eq!(
            (preaching(u), u.inside.is_some()),
            (true, true),
            "preaching, still in the tower"
        );
    }

    #[test]
    fn give_up_and_sulk_bypasses_the_population_cap() {
        let (mut map, _, others) = sermon_scene(&[UnitKind::Warrior]);
        let w = others[0];
        // `sandbox_units()`'s own Red followers (one per kind, posed near the shaman for the marker tests) are
        // otherwise close enough to the filler grid below to trade blows with it over the 20_000-tick runs here,
        // steadily eroding Blue's population back under the cap well before either run ends and silently
        // falsifying this test (found chasing a failure: `w` converted at tick 4282 despite the cap, traced to
        // `w`'s own tribe losing dozens of the filler braves to melee/fire first) - removed, keeping only `w`
        // itself, the one Red unit this test is actually about.
        map.units
            .retain(|u| u.owner != Owner::Tribe(TribeId::Red) || u.id == w);
        // Filled on dry land near the shaman (not drowned at sea, which would shrink the count back
        // under the cap over the long run below): a 14-wide grid south of the centre, well inside the
        // sandbox island's own radius.
        let s = map.shaman_of(TribeId::Blue).unwrap();
        let (ox, oz) = (s.x, s.z);
        for n in 0..MAX_POPULATION {
            let (dx, dz) = (n % 14, n / 14);
            map.spawn(
                TribeId::Blue,
                UnitKind::Brave,
                (ox.wrapping_add(dx * 512), oz.wrapping_add(dz * 512)),
            );
        }
        until(&mut map, 4, |m| listening(m, w)).expect("sat down");
        assert!(
            until(&mut map, 20_000, |m| m
                .unit(w)
                .is_some_and(|u| u.owner == Owner::Tribe(TribeId::Blue)))
            .is_none(),
            "capped: never converts despite plenty of rolls"
        );
        map.ai.push(crate::ai::NativeAi::new(TribeId::Blue));
        map.ai_set_give_up_and_sulk(TribeId::Blue, true);
        until(&mut map, 20_000, |m| {
            m.unit(w)
                .is_some_and(|u| u.owner == Owner::Tribe(TribeId::Blue))
        })
        .expect("GIVE_UP_AND_SULK bypasses the cap");
    }

    #[test]
    fn a_listener_is_locked_out_of_orders_and_conversion_starts_it_afresh() {
        let (mut map, _, others) = sermon_scene(&[UnitKind::Brave]);
        let b = others[0];
        until(&mut map, 4, |m| listening(m, b)).expect("sat down");
        assert!(map.unit(b).unwrap().locked());
        map.apply(&crate::command::Command::OrderUnit {
            player: TribeId::Red,
            unit: b,
            order: crate::unit::Order::MoveTo { x: 0, z: 0 },
        });
        assert!(listening(&map, b), "no order reaches it");
        let u = map.unit_mut(b).unwrap();
        u.health = crate::health::Health::new(10, u.health.max());
        u.statuses.shield = crate::status::Timed::steps(3);
        u.change_owner(TribeId::Blue);
        let u = map.unit(b).unwrap();
        assert_eq!(
            (
                u.owner,
                u.action,
                u.health.is_full(),
                u.statuses.shield.is_on(),
                u.locked()
            ),
            (
                Owner::Tribe(TribeId::Blue),
                Action::Idle,
                true,
                false,
                false
            )
        );
    }

    #[test]
    fn wildmen_and_people_aboard_are_never_preached_to() {
        let (mut map, _, others) = sermon_scene(&[UnitKind::Wildman, UnitKind::Brave]);
        let brave = others[1];
        let at = map.unit(brave).map(|u| (u.x, u.z)).unwrap();
        let balloon = map.add_vehicle(crate::vehicle::Vehicle::new(
            crate::vehicle::VehicleKind::Balloon,
            TribeId::Red,
            at,
            crate::angle::Angle::new(0),
        ));
        map.unit_mut(brave).unwrap().aboard = Some(balloon);
        map.vehicles
            .get_mut(balloon)
            .unwrap()
            .seat(brave, TribeId::Red);
        map.run(Ticks::new(10));
        assert!(!listening(&map, others[0]) && !listening(&map, brave));
    }

    #[test]
    fn an_allys_people_are_never_preached_to() {
        let (mut map, _, others) = sermon_scene(&[UnitKind::Brave]);
        map.tribes = map
            .tribes
            .clone()
            .with_allies([0b0011, 0b0011, 0b0100, 0b1000]);
        map.run(Ticks::new(10));
        assert!(!listening(&map, others[0]));
    }

    #[test]
    fn a_brave_puts_down_its_wood_to_listen() {
        let (mut map, _, others) = sermon_scene(&[UnitKind::Brave]);
        map.unit_mut(others[0]).unwrap().carrying = 1;
        let wood = map.wood.len();
        until(&mut map, 4, |m| listening(m, others[0])).expect("sat down");
        assert_eq!(
            (map.unit(others[0]).unwrap().carrying, map.wood.len()),
            (0, wood + 1)
        );
    }

    /// A warrior of tribe 2 right next to `target`, attacking it, and the challenge started at once.
    fn challenged(map: &mut GameMap, target: UnitId) {
        let at = map
            .unit(target)
            .map(|u| (u.x.wrapping_add(100), u.z))
            .unwrap();
        let foe = map.spawn(TribeId::Yellow, UnitKind::Warrior, at);
        foe.action = Action::Attacking {
            target: Target::Unit(target),
            to: at,
        };
        map.start_challenges();
        assert!(
            matches!(map.unit(target).unwrap().action, Action::Challenge { .. }),
            "challenged"
        );
    }

    #[test]
    fn attacking_a_listener_takes_only_it_away_attacking_the_preacher_ends_every_sermon() {
        let (mut map, p, others) = sermon_scene(&[UnitKind::Brave, UnitKind::Brave]);
        until(&mut map, 4, |m| others.iter().all(|&u| listening(m, u))).expect("both listen");
        challenged(&mut map, others[0]);
        map.tick();
        assert!(!listening(&map, others[0]), "its sermon ended");
        assert!(listening(&map, others[1]), "the other one listens on");
        challenged(&mut map, p);
        map.tick();
        assert!(
            !listening(&map, others[1]),
            "the preacher attacked: every sermon ends"
        );
        assert!(
            matches!(map.unit(others[1]).unwrap().action, Action::Attacking { target: Target::Unit(t), .. } if t == p),
            "its listener turns on it"
        );
    }

    /// A bolt of tribe `owner`, thrown from 20 cells west, about to strike `target`.
    fn bolt_at(map: &mut GameMap, owner: TribeId, target: UnitId) {
        let t = map.unit(target).map(|u| (u.x, u.z)).unwrap();
        let thrower = map
            .spawn(
                owner,
                UnitKind::Firewarrior,
                (t.0.wrapping_sub(20 * 512), t.1),
            )
            .id;
        let height =
            map.terrain
                .height_at(t.0 as u32, t.1 as u32, pop3_format::WORLD_UNITS_PER_CELL)
                + crate::firebolt::BOLT_RISE;
        let at = (t.0.wrapping_sub(100), t.1);
        let bolt = crate::firebolt::Firebolt {
            owner: Owner::Tribe(owner),
            thrower,
            target: Target::Unit(target),
            at,
            height,
            aim: (t.0, t.1, height),
            hits: true,
            bloodlusted: false,
            from_tower: false,
        };
        let id = map.new_id_of();
        map.bolts.insert(id, bolt);
    }

    #[test]
    /// The brave listens a cell away and turns on the preacher once it's struck; by the time the brave reaches it,
    /// the preacher is still locked in its own ground-recovery grace period (a bolt's own hop, `firebolt::steady`,
    /// now also going through `unit::settle_ticks` like any other tumble, docs/todo/units.md "Units" "Ground recovery") and
    /// hasn't resumed preaching yet, so the brave gets there first and fights it instead of being sat back down -
    /// the opposite of this test's own pre-fix finding (sits-it-down-again), a side effect of that fix rather than
    /// something this test originally meant to pin down.
    fn a_preacher_struck_by_a_bolt_is_fought_before_it_recovers_enough_to_preach_again() {
        let mut outcomes = Vec::new();
        for seed in 0..8 {
            let (mut map, p, others) = sermon_scene(&[UnitKind::Brave]);
            map.rng = Lcg(seed);
            let b = others[0];
            until(&mut map, 4, |m| listening(m, b)).expect("sat down");
            bolt_at(&mut map, TribeId::Red, p);
            until(&mut map, 3, |m| m.unit(p).unwrap().thrown()).expect("thrown by the bolt");
            assert!(
                matches!(map.unit(b).unwrap().action, Action::Attacking { target: Target::Unit(t), .. } if t == p),
                "the brave turns on it"
            );
            let fought = |m: &GameMap| {
                matches!(
                    m.unit(p).unwrap().action,
                    Action::Challenge { .. } | Action::Melee { .. }
                )
            };
            let end = until(&mut map, 200, |m| listening(m, b) || fought(m));
            outcomes.push((end.is_some(), fought(&map)));
        }
        assert!(
            outcomes.iter().all(|&(over, fought)| over && fought),
            "{outcomes:?}"
        );
    }

    #[test]
    fn a_brave_listening_right_next_to_a_struck_preacher_reaches_it_first() {
        let (mut map, p, others) = sermon_scene(&[UnitKind::Brave]);
        let b = others[0];
        until(&mut map, 4, |m| listening(m, b)).expect("sat down");
        let at = map.unit(p).map(|u| (u.x.wrapping_add(250), u.z)).unwrap();
        (map.unit_mut(b).unwrap().x, map.unit_mut(b).unwrap().z) = at;
        bolt_at(&mut map, TribeId::Red, p);
        let fought = |m: &GameMap| {
            matches!(
                m.unit(p).unwrap().action,
                Action::Challenge { .. } | Action::Melee { .. }
            )
        };
        until(&mut map, 200, |m| listening(m, b) || fought(m)).expect("one or the other");
        assert!(
            fought(&map),
            "a preacher only hops under a bolt: the brave next to it challenges it before its next look"
        );
    }

    #[test]
    fn the_same_seed_gives_the_same_sermons() {
        let run = || {
            let (mut map, _, _) = sermon_scene(&[UnitKind::Brave, UnitKind::Warrior]);
            map.run(Ticks::new(700));
            (map.units, map.coordinators, map.rng)
        };
        assert_eq!(run(), run());
    }

    #[test]
    fn ordered_to_convert_it_does_not_lose_an_off_rhythm_tick_to_the_targets_own_challenge() {
        // On the very first simulated tick (now == 1), the preacher's look_every(2) does not fire (it only fires on
        // even ticks), yet its ordered target is already right next to it, and that target already decided (on its
        // own, earlier) to attack the preacher back: this is the exact race the preacher must not lose.
        let mut map = GameMap::sandbox_units().seeded(11);
        let s = map.shaman_of(TribeId::Blue).unwrap();
        let at = (s.x.wrapping_add(1024), s.z.wrapping_sub(15 * 512));
        let p = map.spawn(TribeId::Blue, UnitKind::Preacher, at).id;
        let brave = map
            .spawn(
                TribeId::Red,
                UnitKind::Brave,
                (at.0.wrapping_add(100), at.1),
            )
            .id;
        map.apply(&crate::command::Command::OrderUnit {
            player: TribeId::Blue,
            unit: p,
            order: crate::unit::Order::Attack {
                target: Target::Unit(brave),
            },
        });
        map.unit_mut(brave).unwrap().action = Action::Attacking {
            target: Target::Unit(p),
            to: at,
        };
        map.tick();
        assert!(
            listening(&map, brave),
            "the preacher converts it on this very tick, despite being off its look rhythm"
        );
        assert!(
            !matches!(
                map.unit(p).unwrap().action,
                Action::Challenge { .. } | Action::Melee { .. }
            ),
            "it must not end up fighting it instead"
        );
    }

    #[test]
    fn walked_near_an_idle_enemy_on_a_plain_move_order_it_still_converts_it() {
        let mut map = GameMap::sandbox_units().seeded(11);
        let s = map.shaman_of(TribeId::Blue).unwrap();
        let at = (s.x.wrapping_add(1024), s.z.wrapping_sub(15 * 512));
        let p = map.spawn(TribeId::Blue, UnitKind::Preacher, at).id;
        let brave = map
            .spawn(
                TribeId::Red,
                UnitKind::Brave,
                (at.0.wrapping_add(6 * 512), at.1),
            )
            .id;
        let near = (at.0.wrapping_add(5 * 512), at.1);
        map.apply(&crate::command::Command::OrderUnit {
            player: TribeId::Blue,
            unit: p,
            order: crate::unit::Order::MoveTo {
                x: near.0,
                z: near.1,
            },
        });
        let fought = |m: &GameMap| {
            matches!(
                m.unit(p).unwrap().action,
                Action::Challenge { .. } | Action::Melee { .. }
            )
        };
        until(&mut map, 300, |m| listening(m, brave) || fought(m)).expect("one or the other");
        assert!(
            listening(&map, brave),
            "walked close enough to preach on a plain move order, not an attack order: the preacher must still convert it, not fight it"
        );
    }

    fn pulpit(map: &GameMap, p: UnitId) -> Option<Pulpit> {
        match map.unit(p)?.action {
            Action::Preaching(pulpit) => Some(pulpit),
            _ => None,
        }
    }

    #[test]
    fn with_nobody_left_to_listen_it_preaches_on_32_turns_then_stops() {
        let (mut map, p, others) = sermon_scene(&[UnitKind::Brave]);
        until(&mut map, 4, |m| listening(m, others[0])).expect("sat down");
        map.units.retain(|u| u.id != others[0]);
        let stopped = until(&mut map, 100, |m| pulpit(m, p).is_none()).expect("stops");
        assert_eq!(
            stopped,
            EMPTY_END as u32 + 1,
            "past 32 turns with no listener"
        );
    }

    #[test]
    fn a_round_lasts_840_turns_then_starts_again_or_lets_a_waiting_order_go() {
        let (mut map, p, others) = sermon_scene(&[UnitKind::Brave]);
        map.balance.sermons.conv_freq = crate::balance::Turns::new(100_000);
        until(&mut map, 4, |m| listening(m, others[0])).expect("sat down");
        let first = pulpit(&map, p).unwrap().round;
        map.run(ROUND);
        let again = pulpit(&map, p).expect("nothing waits: preaches on").round;
        assert_eq!(again.since(first), ROUND.get() as i32, "a new round");
        let far = map
            .unit(p)
            .map(|u| (u.x.wrapping_add(10 * 512), u.z))
            .unwrap();
        map.unit_mut(p)
            .unwrap()
            .enqueue(crate::unit::Order::MoveTo { x: far.0, z: far.1 });
        until(&mut map, ROUND.get() + 2, |m| pulpit(m, p).is_none())
            .expect("the round over, the waiting order goes");
        assert_eq!(map.unit(p).unwrap().action, Action::Walking { to: far });
        map.tick();
        assert!(!listening(&map, others[0]), "its listener freed");
    }

    #[test]
    fn it_gestures_now_and_then_voiced_with_listeners() {
        let (mut map, p, others) = sermon_scene(&[UnitKind::Brave]);
        map.balance.sermons.conv_freq = crate::balance::Turns::new(100_000);
        until(&mut map, 4, |m| listening(m, others[0])).expect("sat down");
        let round = pulpit(&map, p).unwrap().round;
        let mut seen = Vec::new();
        for _ in 0..400 {
            map.tick();
            if let Some((g, at, voiced)) = pulpit(&map, p).unwrap().gesture
                && !seen.contains(&(g, at))
            {
                assert!(voiced);
                assert_eq!(
                    at.since(round) % GESTURE_EVERY as i32,
                    0,
                    "on the 16-turn rhythm"
                );
                seen.push((g, at));
            }
        }
        assert!(
            (5..=20).contains(&seen.len()),
            "about one in two of 25 chances: {}",
            seen.len()
        );
        assert!(
            seen.iter().any(|&(g, _)| g == Gesture::First)
                && seen.iter().any(|&(g, _)| g == Gesture::Second)
        );
    }

    #[test]
    fn with_more_than_four_listeners_it_sweeps_round_them() {
        let kinds = [UnitKind::Brave; 6];
        let (mut map, p, others) = sermon_scene(&kinds);
        map.balance.sermons.conv_freq = crate::balance::Turns::new(100_000);
        for (k, &o) in others.iter().enumerate() {
            let at = map.unit(p).map(|u| (u.x, u.z)).unwrap();
            let (dx, dz) = [
                (400, 0),
                (-400, 0),
                (0, 400),
                (0, -400),
                (300, 300),
                (-300, -300),
            ][k];
            let u = map.unit_mut(o).unwrap();
            (u.x, u.z) = (at.0.wrapping_add_signed(dx), at.1.wrapping_add_signed(dz));
        }
        until(&mut map, 4, |m| others.iter().all(|&o| listening(m, o))).expect("all sit down");
        let mut facings = std::collections::BTreeSet::new();
        for _ in 0..600 {
            map.tick();
            facings.insert(map.unit(p).unwrap().facing);
        }
        assert!(facings.len() >= 4, "turns round its listeners: {facings:?}");
    }

    #[test]
    fn with_four_or_fewer_it_keeps_facing_the_first() {
        let (mut map, p, others) = sermon_scene(&[UnitKind::Brave, UnitKind::Brave]);
        map.balance.sermons.conv_freq = crate::balance::Turns::new(100_000);
        until(&mut map, 4, |m| others.iter().all(|&o| listening(m, o))).expect("both sit down");
        let facing = map.unit(p).unwrap().facing;
        for _ in 0..300 {
            map.tick();
            assert_eq!(map.unit(p).unwrap().facing, facing);
        }
    }

    #[test]
    fn its_scan_takes_over_an_attack_order_on_a_building_and_the_order_waits() {
        let (mut map, p, others) = sermon_scene(&[UnitKind::Brave]);
        let at = map
            .unit(p)
            .map(|u| (u.x.wrapping_add(20 * 512), u.z))
            .unwrap();
        let hut = map.add_building(crate::building::Building::new(
            crate::building::BuildingKind::Hut { size: 1 },
            TribeId::Red,
            at.0,
            at.1,
            0,
        ));
        map.apply(&crate::command::Command::OrderUnit {
            player: TribeId::Blue,
            unit: p,
            order: crate::unit::Order::Attack {
                target: Target::Building(hut),
            },
        });
        until(&mut map, 4, |m| listening(m, others[0])).expect("the enemy on its way sits down");
        assert!(pulpit(&map, p).is_some());
        assert_eq!(
            map.unit(p).unwrap().queued(),
            &[crate::unit::Order::Attack {
                target: Target::Building(hut)
            }],
            "its attack waits"
        );
    }

    #[test]
    fn ordered_at_one_enemy_it_sits_every_enemy_round_it() {
        let (mut map, p, others) = sermon_scene(&[UnitKind::Brave, UnitKind::Warrior]);
        map.apply(&crate::command::Command::OrderUnit {
            player: TribeId::Blue,
            unit: p,
            order: crate::unit::Order::Attack {
                target: Target::Unit(others[0]),
            },
        });
        map.tick();
        assert!(
            others.iter().all(|&o| listening(&map, o)),
            "the scan, not the order, picks its listeners"
        );
    }

    #[test]
    fn a_convert_walks_off_up_to_a_quarter_quicker() {
        let mut briskest = 0;
        for seed in 0..12 {
            let (mut map, _, others) = sermon_scene(&[UnitKind::Warrior]);
            map.rng = Lcg(seed);
            map.tutorial = true;
            let w = others[0];
            until(&mut map, 400, |m| {
                m.unit(w)
                    .is_some_and(|u| u.owner == Owner::Tribe(TribeId::Blue))
            })
            .expect("converted");
            let u = map.unit(w).unwrap();
            assert!(u.brisk as i32 <= UnitKind::Warrior.default_speed() / 4);
            briskest = briskest.max(u.brisk);
        }
        assert!(briskest > 0);
    }
}
