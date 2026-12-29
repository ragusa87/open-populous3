//! A level played through without anybody, to see that its enemies come when they should and that it can be won: by a
//! player who does nothing, or by a middling one, who is a script (`scripts/player.txt`) and a list of errands for the shaman.
//! It says nothing of how the level feels, nor of what a good player makes of it.

use crate::{Cell, Made};
use game_core::building::BuildingKind;
use game_core::command::Command;
use game_core::map::{GameMap, torus_dist2};
use game_core::outcome::Outcome;
use game_core::slots::cell_centre;
use game_core::spell::Spell;
use game_core::spell_book::SpellKind;
use game_core::tribes::{Owner, TribeId};
use game_core::unit::{Action, Order, Target, Unit, UnitId, UnitKind, is_sea};
use game_core::vehicle::{Vehicle, VehicleKind};
use std::sync::atomic::{AtomicU32, Ordering};

const BLUE: TribeId = TribeId::Blue;
pub const MINUTE: u32 = 720;
/// The shaman thinks this often, in turns.
const THINKS: u32 = 24;

/// An errand of the shaman's, once her tribe has so many people and fighters.
#[derive(Clone, Copy, Debug)]
pub struct Errand {
    pub people: u16,
    pub fighters: u16,
    pub what: What,
}

#[derive(Clone, Copy, Debug)]
pub enum What {
    /// The pyramid on this cell learnt from.
    Learn(Cell),
    /// The totem on this cell prayed at, by the shaman or by so many followers.
    Pray(Cell, usize),
    /// Land bridges until one walks from the first cell to the second.
    Bridge(Cell, Cell),
}

/// How a middling player plays a level.
#[derive(Clone, Copy, Debug)]
pub struct Player {
    /// In the scripts' language, places and shared parts included.
    pub script: &'static str,
    pub errands: &'static [Errand],
    /// Fighters gathered before setting out on foot against the nearest enemies, until those or nearly all of them are
    /// gone; 0: his script does the attacking.
    pub assault: usize,
    /// Where his balloons set the fighters down, when only they lead to the enemy: those on foot there join the assault.
    pub landing: Option<Cell>,
}

/// A tribe at one moment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tribe {
    pub people: usize,
    pub fighters: usize,
    pub buildings: usize,
}

pub struct Game {
    pub map: GameMap,
    player: Option<Player>,
    errand: usize,
    /// Those out on an assault, and how many they were.
    party: (Vec<UnitId>, usize),
    /// More of them for the next, after one that failed.
    more: usize,
}

impl Game {
    /// `made` begun, for `player` or for nobody.
    pub fn new(made: &Made, seed: u32, player: Option<Player>) -> Self {
        static GAMES: AtomicU32 = AtomicU32::new(0);
        let n = GAMES.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("pop3-playtest-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder for the level");
        let files = made.files();
        for (name, bytes) in &files {
            std::fs::write(dir.join(name), bytes).expect("the level's files");
        }
        let map = GameMap::load_custom(&dir.join(&files[0].0)).expect("the level");
        for (name, _) in &files {
            let _ = std::fs::remove_file(dir.join(name));
        }
        let _ = std::fs::remove_dir(&dir);
        let mut map = map.seeded(seed);
        if let Some(p) = &player {
            let script = made
                .compiled(p.script)
                .unwrap_or_else(|e| panic!("the player's script: {e}"));
            map.steer(BLUE, &script).expect("the player's script");
        }
        Game {
            map,
            player,
            errand: 0,
            party: (Vec::new(), 0),
            more: 0,
        }
    }

    /// `turns` more turns, fewer when the game ends; how it ended.
    pub fn play(&mut self, turns: u32) -> Option<Outcome> {
        for _ in 0..turns {
            if self.map.outcome.is_some() {
                break;
            }
            // A message's dialog holds the turn until its OK.
            self.map.apply(&Command::CloseMessage {
                player: BLUE,
                delete: true,
            });
            if self.player.is_some() && self.map.now.to_wire().is_multiple_of(THINKS) {
                self.think();
                self.fly();
                self.assault();
            }
            self.map.tick();
        }
        self.map.outcome
    }

    pub fn minutes(&self) -> u32 {
        self.map.now.to_wire() / MINUTE
    }

    pub fn tribe(&self, tribe: TribeId) -> Tribe {
        let own = || {
            self.map
                .units
                .iter()
                .filter(|u| u.owner == tribe && u.is_person())
        };
        Tribe {
            people: own().count(),
            fighters: own().filter(|u| fights(u.kind)).count(),
            buildings: self
                .map
                .buildings
                .iter()
                .filter(|b| b.owner == tribe)
                .count(),
        }
    }

    /// The people of other tribes within `cells` of a cell.
    pub fn strangers(&self, cell: Cell, cells: i64) -> usize {
        let at = centre(cell);
        self.map
            .units
            .iter()
            .filter(|u| u.is_person() && u.owner != BLUE && u.owner.tribe().is_some())
            .filter(|u| torus_dist2(at, (u.x, u.z)) <= (cells * 512).pow(2))
            .count()
    }

    /// Those out on an assault: what they do and where, one line.
    pub fn party(&self) -> String {
        let mut what = std::collections::BTreeMap::new();
        for u in self.party.0.iter().filter_map(|&u| self.map.unit(u)) {
            let doing = format!("{:?}", u.action);
            let doing = doing
                .split([' ', '{', '('])
                .next()
                .unwrap_or_default()
                .to_string();
            let cell = (u.x / 4096 * 8, u.z / 4096 * 8);
            *what.entry((cell, doing, u.inside.is_some())).or_insert(0) += 1;
        }
        format!("{} of {}: {what:?}", self.party.0.len(), self.party.1)
    }

    /// How many of the player's errands are done.
    pub fn errands_done(&self) -> usize {
        self.errand
    }

    fn think(&mut self) {
        let Some(shaman) = self.map.shaman_of(BLUE) else {
            return;
        };
        let (id, at, free) = (shaman.id, (shaman.x, shaman.z), shaman.is_free());
        if !shaman.is_alive() || shaman.casting().is_some() || shaman.walking_to_cast().is_some() {
            return;
        }
        if self.defend(at) {
            return;
        }
        if self.go(id, at, free) || !free {
            return;
        }
        if !self.convert(at) {
            self.home(id, at);
        }
    }

    /// Fire, a swarm, lightning or a Blast at whoever comes near her.
    fn defend(&mut self, at: (u16, u16)) -> bool {
        for kind in [
            SpellKind::Firestorm,
            SpellKind::Swarm,
            SpellKind::Lightning,
            SpellKind::Blast,
        ] {
            let Some(range) = self.map.cast_range(BLUE, kind) else {
                continue;
            };
            if !self.map.has_cast(BLUE, kind) {
                continue;
            }
            let near = self
                .map
                .units
                .iter()
                .filter(|u| u.is_person() && u.in_the_open())
                .filter(|u| u.owner.tribe().is_some() && !self.map.tribes.friendly(BLUE, u.owner))
                .map(|u| (torus_dist2(at, (u.x, u.z)), (u.x, u.z)))
                .filter(|n| n.0 <= (range as i64).pow(2))
                // Fire from the sky is not for the ground she stands on.
                .filter(|n| kind != SpellKind::Firestorm || n.0 > (6i64 * 512).pow(2))
                .min();
            if let Some((_, to)) = near {
                return self.cast(kind, to, at);
            }
        }
        false
    }

    fn cast(&mut self, kind: SpellKind, to: (u16, u16), from: (u16, u16)) -> bool {
        let Some(spell) = Spell::aimed(kind, to, from) else {
            return false;
        };
        self.map.apply(&Command::Cast {
            player: BLUE,
            spell,
            on: None,
        });
        true
    }

    /// Her errand under way or due; whether it keeps her.
    fn go(&mut self, id: UnitId, at: (u16, u16), free: bool) -> bool {
        let errands = self.player.map_or(&[][..], |p| p.errands);
        let Some(errand) = errands.get(self.errand) else {
            return false;
        };
        let own = self.tribe(BLUE);
        if own.people < errand.people as usize || own.fighters < errand.fighters as usize {
            return false;
        }
        match errand.what {
            What::Learn(cell) => {
                let vault = self.map.buildings.iter().position(|b| {
                    b.kind == BuildingKind::Vault && ((b.x / 512) as u8, (b.z / 512) as u8) == cell
                });
                let vault = vault.unwrap_or_else(|| panic!("no pyramid on {cell:?}"));
                if self.map.head_triggers_left(centre(cell)) == 0 {
                    self.errand += 1;
                    return false;
                }
                if free {
                    let orders = self.map.worship_orders(BLUE, &[id], vault);
                    for o in &orders {
                        self.map.apply(o);
                    }
                }
                true
            }
            What::Pray(cell, people) => {
                let totem = self
                    .map
                    .totems
                    .iter()
                    .position(|t| ((t.x / 512) as u8, (t.z / 512) as u8) == cell);
                let totem = totem.unwrap_or_else(|| panic!("no totem on {cell:?}"));
                if self.map.totems[totem].given > 0 {
                    self.errand += 1;
                    return false;
                }
                let praying = self.map.totems[totem].queue.len();
                let who: Vec<UnitId> = if people == 0 {
                    vec![id]
                } else if praying < people {
                    let own = self.map.units.iter();
                    own.filter(|u| u.owner == BLUE && u.kind == UnitKind::Brave && u.is_free())
                        .map(|u| u.id)
                        .take(people - praying)
                        .collect()
                } else {
                    Vec::new()
                };
                if people > 0 || free {
                    let orders = self.map.totem_orders(BLUE, &who, totem);
                    for o in &orders {
                        self.map.apply(o);
                    }
                }
                people == 0
            }
            What::Bridge(from, to) => {
                let wide = |c: Cell| (c.0 as i32, c.1 as i32);
                if self.map.walk_leads(wide(from), wide(to)) {
                    self.errand += 1;
                    return false;
                }
                // From the last cell of the straight line she can walk to, as far along it as the spell goes.
                let (dx, dz) = (to.0 as i32 - from.0 as i32, to.1 as i32 - from.1 as i32);
                let steps = dx.abs().max(dz.abs()).max(1);
                let on = |k: i32| {
                    (
                        from.0 as i32 + dx * k / steps,
                        from.1 as i32 + dz * k / steps,
                    )
                };
                let last = (0..steps)
                    .take_while(|&k| self.map.walk_leads(wide(from), on(k)))
                    .last()
                    .unwrap_or(0);
                let start = cell_centre(on(last));
                let range = self.map.cast_range(BLUE, SpellKind::LandBridge);
                let reach = range.unwrap_or(0) as i64 * 97 / 100;
                if torus_dist2(at, start) > 1024i64.pow(2) {
                    if free {
                        self.walk(id, start);
                    }
                } else if self.map.has_cast(BLUE, SpellKind::LandBridge) {
                    let end = (last..=steps)
                        .rev()
                        .filter(|&k| !is_sea(&self.map.terrain, on(k)))
                        .map(|k| cell_centre(on(k)))
                        .find(|&p| torus_dist2(at, p) <= reach.pow(2));
                    if let Some(end) = end {
                        self.cast(SpellKind::LandBridge, end, at);
                    }
                }
                true
            }
        }
    }

    /// Balloons leave together once six of them carry two each; one of the two gets off, the other flies back for the next.
    fn fly(&mut self) {
        let Some(landing) = self.player.and_then(|p| p.landing) else {
            return;
        };
        let to = centre(landing);
        let map = &self.map;
        let near = |p: (u16, u16), cells: i64| torus_dist2(to, p) <= (cells * 512).pow(2);
        let ours = |u: &UnitId| map.unit(*u).is_some_and(|u| u.owner == BLUE);
        let balloons = || {
            (map.vehicles.iter())
                .filter(|(_, v)| v.kind == VehicleKind::Balloon && v.passengers.iter().all(ours))
        };
        let full = |v: &Vehicle| v.passengers.len() >= 2 && !near((v.x, v.z), 6);
        let leave = balloons().filter(|(_, v)| full(v)).count() >= 6;
        let mut orders = Vec::new();
        let mut taken = Vec::new();
        for (id, v) in balloons() {
            let (vehicle, player) = (id, BLUE);
            let at = (v.x, v.z);
            match v.passengers.len() {
                2.. if near(at, 6) => orders.push(Command::GetOffOne { player, vehicle }),
                2.. if leave || near(at, 40) => {
                    orders.push(Command::MoveVehicle {
                        player,
                        vehicle,
                        to,
                    });
                }
                1 if near(at, 30) => {
                    if let Some(s) = map.sites.iter().find(|s| s.owner == BLUE) {
                        let to = (s.x, s.z);
                        orders.push(Command::MoveVehicle {
                            player,
                            vehicle,
                            to,
                        });
                    }
                }
                0 | 1 if !near(at, 30) => {
                    let ready = map.units.iter().filter(|u| {
                        u.owner == BLUE
                            && matches!(u.kind, UnitKind::Warrior | UnitKind::Firewarrior)
                            && u.in_the_open()
                            && !near((u.x, u.z), 30)
                            && (u.is_free() || matches!(u.action, Action::AroundFire { .. }))
                    });
                    let ready = ready.filter(|u| !taken.contains(&u.id));
                    if let Some(u) = ready.min_by_key(|u| torus_dist2(at, (u.x, u.z))) {
                        taken.push(u.id);
                        orders.push(Command::OrderUnit {
                            player,
                            unit: u.id,
                            order: Order::Board { vehicle },
                        });
                    }
                }
                _ => {}
            }
        }
        for o in &orders {
            self.map.apply(o);
        }
    }

    /// His fighters set out once there are enough of them, a fifth staying at home; each one without anything to do goes
    /// for the nearest enemy by him, else for the nearest building of the weakest tribe, until less than a quarter of them are left.
    fn assault(&mut self) {
        let enough = self.player.map_or(0, |p| p.assault);
        if enough == 0 {
            return;
        }
        let map = &self.map;
        let ready = |u: &&Unit| {
            u.owner == BLUE
                && fights(u.kind)
                && u.is_alive()
                && u.in_the_open()
                && (u.is_free() || matches!(u.action, Action::AroundFire { .. }))
        };
        let (party, were) = &mut self.party;
        party.retain(|&id| {
            map.unit(id)
                .is_some_and(|u| u.is_alive() && u.owner == BLUE)
        });
        if party.len() * 4 < *were || party.is_empty() {
            if *were > 0 {
                self.more = (self.more + 3).min(12);
            }
            (*party, *were) = (Vec::new(), 0);
        }
        // Half as many again follow while they are out.
        let wanted = if *were == 0 {
            enough + self.more
        } else {
            enough / 2
        };
        let more: Vec<UnitId> = (map.units.iter().filter(ready).map(|u| u.id))
            .filter(|id| !party.contains(id))
            .collect();
        if more.len() >= wanted {
            party.extend(&more[..more.len() * 4 / 5]);
            *were = party.len();
        }
        let cell = |(x, z): (u16, u16)| ((x / 512) as i32, (z / 512) as i32);
        let enemy = |t: Owner| t.tribe().is_some() && !map.tribes.friendly(BLUE, t);
        // The weakest first, one after the other.
        let alive = |t: &TribeId| {
            let own = map.units.iter().filter(|u| u.owner == *t && u.is_person());
            (own.count(), *t as usize)
        };
        let foes = map
            .tribes
            .all()
            .filter(|&t| t != BLUE && !map.tribes.friendly(BLUE, t));
        // Whom nobody walks to is left alone.
        let from = party.first().and_then(|&u| map.unit(u)).map(|u| (u.x, u.z));
        let reached = |t: &TribeId| {
            let site = map.sites.iter().find(|s| s.owner == *t).map(|s| (s.x, s.z));
            from.zip(site)
                .is_some_and(|(a, b)| map.walk_leads(cell(a), cell(b)))
        };
        let foe = foes
            .filter(|t| alive(t).0 > 0)
            .min_by_key(|t| (!reached(t), alive(t)));
        let mut orders = Vec::new();
        for u in party.iter().filter_map(|&id| map.unit(id)).filter(ready) {
            let at = (u.x, u.z);
            let people = map.units.iter().filter(|t| {
                enemy(t.owner)
                    && t.is_person()
                    && t.in_the_open()
                    && game_core::attack::may_attack(u, t)
            });
            let mut people: Vec<_> = people
                .map(|t| (torus_dist2(at, (t.x, t.z)), (t.x, t.z), Target::Unit(t.id)))
                .collect();
            people.sort_by_key(|t| t.0);
            let near = people.iter().filter(|t| t.0 < (9i64 * 512).pow(2)).take(4);
            let houses = map
                .buildings
                .iter()
                .filter(|b| foe.is_some_and(|t| b.owner == t));
            let mut houses: Vec<_> = houses
                .map(|b| (torus_dist2(at, b.door()), b.door(), Target::Building(b.id)))
                .collect();
            houses.sort_by_key(|t| t.0);
            let of = |t: &Target| match *t {
                Target::Unit(id) => map
                    .unit(id)
                    .is_some_and(|t| foe.is_some_and(|f| t.owner == f)),
                Target::Building(_) => false,
            };
            let far = people.iter().filter(|t| of(&t.2)).take(6);
            let target = near
                .chain(houses.iter())
                .chain(far)
                .find(|t| map.walk_leads(cell(at), cell(t.1)));
            if let Some(&(_, (x, z), target)) = target {
                let order = if u.kind == UnitKind::Preacher {
                    Order::MoveTo { x, z }
                } else {
                    Order::Attack { target }
                };
                orders.push(Command::OrderUnit {
                    player: BLUE,
                    unit: u.id,
                    order,
                });
            }
        }
        for o in &orders {
            self.map.apply(o);
        }
    }

    fn walk(&mut self, unit: UnitId, (x, z): (u16, u16)) {
        self.map.apply(&Command::OrderUnit {
            player: BLUE,
            unit,
            order: Order::MoveTo { x, z },
        });
    }

    /// Convert at the nearest wild people she can walk to.
    fn convert(&mut self, at: (u16, u16)) -> bool {
        if !self.map.has_cast(BLUE, SpellKind::Convert) {
            return false;
        }
        let cell = |(x, z): (u16, u16)| ((x / 512) as i32, (z / 512) as i32);
        let mut wild: Vec<(i64, (u16, u16))> = self
            .map
            .units
            .iter()
            .filter(|u| u.kind == UnitKind::Wildman)
            .map(|u| (torus_dist2(at, (u.x, u.z)), (u.x, u.z)))
            .collect();
        wild.sort_unstable();
        let near = wild
            .into_iter()
            .take(12)
            .find(|w| self.map.walk_leads(cell(at), cell(w.1)));
        // Walked to first: out of range, the cast itself would lead her straight at a cliff between them.
        let range = self.map.cast_range(BLUE, SpellKind::Convert).unwrap_or(0) as i64;
        let id = self.map.shaman_of(BLUE).map(|s| s.id);
        match (near, id) {
            (Some((d, to)), _) if d <= (range * 9 / 10).pow(2) => {
                self.cast(SpellKind::Convert, to, at)
            }
            (Some((_, to)), Some(id)) => {
                self.walk(id, to);
                true
            }
            _ => false,
        }
    }

    /// Back to her circle when she has nothing to do; behind her fighters when they are out.
    fn home(&mut self, id: UnitId, at: (u16, u16)) {
        let out = || self.party.0.iter().filter_map(|&u| self.map.unit(u));
        // Those a preacher holds first: her Blast frees them.
        let held = out().find(|u| matches!(u.action, Action::Listening { .. }));
        let middle = held.or_else(|| out().nth(self.party.0.len() / 2));
        if let Some(there) = middle.map(|u| (u.x, u.z)) {
            if torus_dist2(at, there) > (5i64 * 512).pow(2) {
                self.walk(id, there);
            }
            return;
        }
        let site = self.map.sites.iter().find(|s| s.owner == BLUE);
        if let Some(home) = site.map(|s| (s.x, s.z))
            && torus_dist2(at, home) > (6i64 * 512).pow(2)
        {
            self.walk(id, home);
        }
    }
}

fn fights(kind: UnitKind) -> bool {
    use UnitKind::{Firewarrior, Preacher, Warrior};
    matches!(kind, Warrior | Firewarrior | Preacher)
}

fn centre((x, z): Cell) -> (u16, u16) {
    cell_centre((x as i32, z as i32))
}
