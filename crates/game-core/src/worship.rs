//! Praying for rewards (docs/specs/worship.md). At a vault of knowledge, the shaman: ordered there she
//! walks to its door and prays (`Action::Worshipping`); its gauge fills while she prays or is inside
//! and drains otherwise (`Vault::tick`). Full, she walks in to its middle, which grants its reward,
//! then walks out; from going in until she is out no order reaches her (`GameMap::locked`).
//! At a totem, the tribe's units (or only the shaman): each walks to a spot around it and prays; each
//! tribe's first `Totem::prayers` count (`Totem::queue`), its gauge fills on the soft curve of how many
//! count and drains linearly (`gauge::step`); full, its gifts go to the tribe, as many times as the
//! totem allows. A vault is keyed by its stored corner, a totem by its centre: never the same point.

use crate::build_book::BuildAvailability;
use crate::building::{BuildingKind, Reward};
use crate::command::Command;
use crate::mana::Mana;
use crate::map::GameMap;
use crate::spell_book::{Availability, SpellBook, SpellKind};
use crate::terrain::DirtyRect;
use crate::totem::{TRIBES, TotemId};
use crate::tribes::{Owner, TribeId};
use crate::unit::{Action, Inside, Order, UnitId, UnitKind, WorshipAt, torus_delta};

/// Within this many world units of the vault's middle she has reached it.
const MIDDLE: i32 = 64;
/// The ground this close to a totem's centre (world units, either axis) is on it.
pub const TOTEM_MARGIN: i32 = 320;

/// Turns a freed prisoner stands at the prison's door before she is free [exe].
pub const FREED: crate::time::Ticks = crate::time::Ticks::new(32);
/// A prisoner's waits between strolls, turns: the shortest and how many more it may draw [exe].
pub const PACE_WAIT: (u32, u32) = (16, 32);
/// How far from the prison's middle she strolls, each axis, world units [guess].
pub const PACE_REACH: i32 = 280;

/// A prisoner's pacing: standing a while, or strolling to a point of the prison's floor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Pace {
    Waiting(crate::time::Countdown),
    Strolling((u16, u16)),
}

/// A wait drawn from `roll`: 16 to 47 turns.
pub fn pace_wait(roll: u32) -> crate::time::Countdown {
    crate::time::Countdown::new(crate::time::Ticks::new(PACE_WAIT.0 + roll % PACE_WAIT.1))
}

/// The prison-local point a stroll heads for, from two rolls: within `PACE_REACH` of its middle.
pub fn pace_point(prison: &crate::building::Building, rx: u32, rz: u32) -> (u16, u16) {
    let offset = prison.kind.footprint().offset;
    let span = 2 * PACE_REACH as u32 + 1;
    prison.local_point((
        offset.0 + (rx % span) as i32 - PACE_REACH,
        offset.1 + (rz % span) as i32 - PACE_REACH,
    ))
}

/// A rising or sinking head wears the buildings round it on this rhythm (rev/worship.md "Worship: totem re-arm, head
/// damage, gift effects, cinematic, prison" [exe]).
pub const HEAD_DAMAGE_EVERY: crate::time::Every = crate::time::Every::new(32);

/// `GET_HEAD_TRIGGER_COUNT` for a disabled trigger: negative [exe]; which number is not traced [guess].
pub const DISABLED: i32 = -1;

impl GameMap {
    /// The vault of knowledge whose footprint (grown by `enter::ENTER_MARGIN`) holds `at`, if it still
    /// teaches (not spent).
    pub fn vault_at(&self, at: (u16, u16)) -> Option<usize> {
        self.buildings.iter().position(|b| {
            b.vault.is_some_and(|v| !v.is_spent()) && b.covers(at, crate::enter::ENTER_MARGIN)
        })
    }

    /// The order sending the player's shaman among `units` to pray at the vault `vault` (index), if
    /// she is among them.
    pub fn worship_orders(&self, player: TribeId, units: &[UnitId], vault: usize) -> Vec<Command> {
        let Some(b) = self
            .buildings
            .get(vault)
            .filter(|b| b.kind == BuildingKind::Vault)
        else {
            return Vec::new();
        };
        let at = WorshipAt::Vault { corner: (b.x, b.z) };
        self.units
            .iter()
            .filter(|u| u.owner == player && u.kind == UnitKind::Shaman && units.contains(&u.id))
            .map(|u| Command::OrderUnit {
                player,
                unit: u.id,
                order: Order::Worship { at },
            })
            .collect()
    }

    /// The totem within `TOTEM_MARGIN` of world point `at` (on the torus).
    pub fn totem_at(&self, at: (u16, u16)) -> Option<usize> {
        self.totems.iter().position(|t| {
            !t.is_gone()
                && torus_delta(t.x, at.0).abs() <= TOTEM_MARGIN
                && torus_delta(t.z, at.1).abs() <= TOTEM_MARGIN
        })
    }

    /// Orders sending the player's units among `units` that may pray at totem `totem` (index) there:
    /// the shaman only for a shaman-only totem, else the followers and the shaman; none at an
    /// exhausted totem.
    pub fn totem_orders(&self, player: TribeId, units: &[UnitId], totem: usize) -> Vec<Command> {
        let Some(t) = self
            .totems
            .get(totem)
            .filter(|t| !t.is_exhausted() && !t.dormant)
        else {
            return Vec::new();
        };
        let at = WorshipAt::Totem { id: t.id };
        // A ghost shaman can't worship a shaman-only totem either (docs/plans/ghost.md): "has no real body".
        let may = |u: &crate::unit::Unit| {
            if t.shaman_only {
                u.kind == UnitKind::Shaman && !u.statuses.ghost
            } else {
                u.kind != UnitKind::Wildman
            }
        };
        self.units
            .iter()
            .filter(|u| u.owner == player && u.is_alive() && units.contains(&u.id) && may(u))
            .map(|u| Command::OrderUnit {
                player,
                unit: u.id,
                order: Order::Worship { at },
            })
            .collect()
    }

    /// `PRAY_AT_HEAD n marker` (ai-scripts.md "People, buildings and orders"): `n` of `owner`'s people nearest the
    /// head on the marker's cell, among those allowed to pray there and not already praying at it, go pray. At a
    /// shaman-only head that is the shaman alone [guess: "followers" in the docs, but no one else could fill it].
    pub(crate) fn ai_pray_at_head(&mut self, owner: TribeId, n: usize, marker: i32) {
        let Some(at) = self.marker_pos(marker).map(|(x, z)| (x + 256, z + 256)) else {
            return;
        };
        let Some(totem) = self.totem_at(at) else {
            return;
        };
        let t = &self.totems[totem];
        let (centre, praying) = ((t.x, t.z), WorshipAt::Totem { id: t.id });
        let mut people: Vec<&crate::unit::Unit> = self
            .units
            .iter()
            .filter(|u| {
                u.owner == owner && u.is_alive() && u.action != Action::Worshipping { at: praying }
            })
            .collect();
        people.sort_by_key(|u| (crate::map::torus_dist2((u.x, u.z), centre), u.id));
        let ids: Vec<UnitId> = people.iter().map(|u| u.id).collect();
        for c in self.totem_orders(owner, &ids, totem).into_iter().take(n) {
            self.apply(&c);
        }
    }

    /// Unit `i` takes `Order::Worship`: at a vault the living shaman walks to its door, at a totem a
    /// unit allowed to pray there walks to a free spot around it, to pray there.
    pub(crate) fn go_worship(&mut self, i: usize, at: WorshipAt) {
        match at {
            WorshipAt::Totem { id } => self.go_pray_at_totem(i, id),
            WorshipAt::Vault { corner } => {
                let Some(b) = self.building_at_corner(corner).map(|k| &self.buildings[k]) else {
                    return;
                };
                if self.units[i].kind != UnitKind::Shaman
                    || self.units[i].statuses.ghost
                    || b.vault.is_none_or(|v| v.is_spent())
                {
                    return;
                }
                let door = b.door();
                self.units[i].go_worship(at, door);
            }
        }
    }

    fn go_pray_at_totem(&mut self, i: usize, totem: TotemId) {
        let Some(t) = self.totems.iter().find(|t| t.id == totem) else {
            return;
        };
        let u = &self.units[i];
        if t.dormant {
            return;
        }
        let allowed = if t.shaman_only {
            u.kind == UnitKind::Shaman && !u.statuses.ghost
        } else {
            u.kind != UnitKind::Wildman
        };
        if !allowed || !u.is_alive() || t.is_exhausted() {
            return;
        }
        let site = (t.x, t.z);
        let (id, me) = (u.id, (u.x, u.z));
        let taken = self.taken_spots(&[id]);
        let spots = crate::slots::free_spots_near(
            &self.ground(),
            crate::slots::spot_of(site),
            &taken,
            t.prayers as usize + 8,
        );
        if let Some(stand) = spots
            .iter()
            .map(|&s| crate::slots::spot_centre(s))
            .filter(|&p| p != site)
            .min_by_key(|&p| crate::map::torus_dist2(me, p))
        {
            self.units[i].go_worship(WorshipAt::Totem { id: totem }, stand);
        }
    }

    /// `GET_HEAD_TRIGGER_COUNT` (ai-scripts.md): the gifts the trigger at world point `at` has left - a totem on its
    /// cell (`NumOccurences` less those given), else a vault there (1 until it granted), else a trigger thing there
    /// (`NumOccurences` less its firings, `DISABLED` once disabled) - 0 for none, one gone or one without a limit. [ours: "left" rather than "given" read from level 1's script, which tells of the vault's
    /// discovery on `< 1`]
    pub fn head_triggers_left(&self, at: (u16, u16)) -> i32 {
        let cell = |p: (u16, u16)| (p.0 / 512, p.1 / 512);
        if let Some(t) = self.totems.iter().find(|t| cell((t.x, t.z)) == cell(at)) {
            return if t.removed {
                0
            } else {
                t.occurrences.saturating_sub(t.given) as i32
            };
        }
        let vault = self
            .buildings
            .iter()
            .find_map(|b| b.vault.filter(|_| b.covers(at, 0)));
        if let Some(v) = vault {
            return matches!(v.phase, crate::vault::VaultPhase::Praying { .. }) as i32;
        }
        let trigger = self.triggers.iter().find(|t| t.cell == cell(at));
        trigger.map_or(0, |t| {
            if t.enabled {
                t.occurrences.saturating_sub(t.fired) as i32
            } else {
                DISABLED
            }
        })
    }

    /// `REMOVE_HEAD_AT_POS` (ai-scripts.md "Level events"): the totem on world point `at`'s cell sinks at once, as an
    /// exhausted one does after its last gift, its prayers sent away; a dormant one never rises [guess: what the
    /// original does with a head not up yet is not traced].
    pub(crate) fn remove_head(&mut self, at: (u16, u16)) {
        let cell = |p: (u16, u16)| (p.0 / 512, p.1 / 512);
        if let Some(t) = self
            .totems
            .iter_mut()
            .find(|t| cell((t.x, t.z)) == cell(at))
            .filter(|t| !t.sinks())
        {
            t.removed = true;
            t.since_given = 0;
        }
    }

    /// Each tick, each totem: its queue keeps the units praying at it in the order they started; on
    /// `gauge::RHYTHM`'s ticks each tribe's gauge fills with its first `prayers` of them on the soft
    /// curve, drains linearly without any; full, the tribe gets the gifts, its gauge starts again, and
    /// an exhausted totem sends its prayers away. The ground its gifts reshaped at once.
    pub(crate) fn tend_totems(&mut self) -> Vec<DirtyRect> {
        let mut dirty = Vec::new();
        let update = crate::gauge::RHYTHM.fires(self.now, 0);
        for k in 0..self.totems.len() {
            let at = WorshipAt::Totem {
                id: self.totems[k].id,
            };
            let praying: Vec<UnitId> = self
                .units
                .iter()
                .filter(|u| u.is_alive() && u.action == Action::Worshipping { at })
                .map(|u| u.id)
                .collect();
            let walked_in = {
                let t = &self.totems[k];
                (t.walk_in && update && t.firing.is_none() && !t.dormant && !t.is_exhausted())
                    .then(|| self.walk_in_driver(k))
                    .flatten()
            };
            let totem = &mut self.totems[k];
            let mut rose = false;
            if let Some(rise) = totem.rising.as_mut() {
                if rise.tick() {
                    totem.rising = None;
                    rose = true;
                }
            }
            if totem.given > 0 || totem.removed {
                totem.since_given = totem.since_given.saturating_add(1);
            }
            totem.queue.retain(|id| praying.contains(id));
            for id in praying {
                if !totem.queue.contains(&id) {
                    totem.queue.push(id);
                }
            }
            let mut full = Vec::new();
            if let Some(mut firing) = totem.firing {
                if firing.left.tick() {
                    full.push(firing.tribe);
                } else {
                    totem.firing = Some(firing);
                }
            } else if totem.walk_in {
                full.extend(walked_in);
                totem.wait_to_fire(&mut full);
            } else {
                for tribe in 0..TRIBES {
                    let count = totem
                        .queue
                        .iter()
                        .filter(|id| {
                            self.units
                                .iter()
                                .any(|u| u.id == **id && u.owner == TribeId::ALL[tribe])
                        })
                        .count() as u16;
                    if update {
                        totem.gauges[tribe] = crate::gauge::step(
                            totem.gauges[tribe],
                            count,
                            totem.prayers,
                            totem.full(),
                        );
                    }
                    if count > 0 && totem.gauges[tribe] == totem.full() {
                        full.push(TribeId::ALL[tribe]);
                    }
                }
                totem.wait_to_fire(&mut full);
            }
            for tribe in full {
                if self.totems[k].is_exhausted() {
                    break;
                }
                let totem = &mut self.totems[k];
                totem.gauges[tribe.as_usize()] = 0;
                totem.gave();
                let from = (totem.x, totem.z);
                for gift in totem.gifts.clone() {
                    dirty.extend(self.discover(tribe, gift, from));
                }
            }
            if self.totems[k].is_exhausted() {
                for id in std::mem::take(&mut self.totems[k].queue) {
                    if let Some(u) = self.unit_mut(id) {
                        u.start(Order::Stop);
                    }
                }
            }
            if rose {
                self.head_risen(k);
            } else if self.totems[k].moving() && HEAD_DAMAGE_EVERY.fires(self.now, 0) {
                self.head_shake(k);
            }
        }
        dirty
    }

    /// The tribe setting off walk-in totem `k` (`Totem::walk_in`) on this gauge update: the one with the most people
    /// (shamans only for a shaman's totem), not ghosts, in the `(2 radius + 1)²` cells around it, the lowest on a
    /// tie (rev/worship.md "The gauge", "Level triggers").
    fn walk_in_driver(&self, k: usize) -> Option<TribeId> {
        let t = &self.totems[k];
        let (r, size) = (t.radius as i32, self.terrain.size() as i32);
        let c = ((t.x / 512) as i32, (t.z / 512) as i32);
        let near = |a: i32, b: i32| (a - b).rem_euclid(size).min((b - a).rem_euclid(size)) <= r;
        let mut counts = [0u32; TRIBES];
        for u in &self.units {
            if !u.is_alive() || u.statuses.ghost || t.shaman_only && u.kind != UnitKind::Shaman {
                continue;
            }
            let (cx, cz) = u.cell();
            if let Some(tribe) = u.owner.tribe().filter(|_| near(cx, c.0) && near(cz, c.1)) {
                if tribe.as_usize() < TRIBES {
                    counts[tribe.as_usize()] += 1;
                }
            }
        }
        crate::trigger::driver(&counts)
    }

    /// The cells of the 3 x 3 around totem `k`'s cell.
    fn head_cells(&self, k: usize) -> Vec<(i32, i32)> {
        let size = self.terrain.size() as i32;
        let t = &self.totems[k];
        let c = ((t.x / 512) as i32, (t.z / 512) as i32);
        (-1..=1)
            .flat_map(|dz| (-1..=1).map(move |dx| (dx, dz)))
            .map(|(dx, dz)| ((c.0 + dx).rem_euclid(size), (c.1 + dz).rem_euclid(size)))
            .collect()
    }

    /// Each building cell among totem `k`'s 3 x 3 (a building covering several of them once per cell) worn by the
    /// share `1 / divisor` of its wear limit.
    fn wear_head_cells(&mut self, k: usize, divisor: u16) {
        for cell in self.head_cells(k) {
            let Some(id) = self.walls.at(cell) else {
                continue;
            };
            let Some(limit) = self
                .building(id)
                .and_then(|b| crate::wreck::wear_limit(b.kind))
            else {
                continue;
            };
            self.wear(id, limit / divisor, None);
        }
    }

    /// A head rising or sinking (rev/worship.md "Worship: totem re-arm, head damage, gift effects, cinematic,
    /// prison" [exe]): every `HEAD_DAMAGE_EVERY` turns a quarter of a wear limit on each building cell round it.
    fn head_shake(&mut self, k: usize) {
        self.wear_head_cells(k, 4);
    }

    /// A head done rising (same section): a full wear limit on each building cell round it, the plans there
    /// deleted, everything that burns there set alight and the ground fires there put out.
    fn head_risen(&mut self, k: usize) {
        self.wear_head_cells(k, 1);
        let cells = self.head_cells(k);
        let centre = |c: (i32, i32)| ((c.0 * 512 + 256) as u16, (c.1 * 512 + 256) as u16);
        let plans: Vec<crate::building::BuildingId> = self
            .buildings
            .iter()
            .filter(|b| {
                b.stage() == crate::building::Stage::Blueprint
                    && cells.iter().any(|&c| b.covers(centre(c), 0))
            })
            .map(|b| b.id)
            .collect();
        for id in plans {
            if let Some(i) = self.building_index(id) {
                self.remove_building(i);
            }
        }
        for &c in &cells {
            if self.flammable(c) {
                self.burn_cell_at(c);
            }
        }
        self.effects.retain(|_, e| {
            !(matches!(e.kind, crate::effect::EffectKind::GroundFire)
                && cells.contains(&(crate::unit::cell_of(e.x), crate::unit::cell_of(e.z))))
        });
    }

    /// Unit `i` is locked (`Unit::locked`: tumbling or lifted) or inside a vault (walking in, at its
    /// middle, walking out): no order reaches it.
    pub fn locked(&self, i: usize) -> bool {
        if self.units[i].locked() || self.imprisoned(i) {
            return true;
        }
        let Some(inside) = self.units[i].inside else {
            return false;
        };
        self.building(inside.building)
            .is_some_and(|b| b.vault.is_some())
    }

    /// Whether unit `i` is an imprisoned shaman (rev/worship.md "Worship: totem re-arm, head damage, gift effects,
    /// cinematic, prison", person state 42): a shaman inside a prison. She stays in, taking no orders, until the
    /// prison goes (`free_prisoners`).
    pub fn imprisoned(&self, i: usize) -> bool {
        let u = &self.units[i];
        u.kind == UnitKind::Shaman
            && u.inside.is_some_and(|inside| {
                self.building(inside.building)
                    .is_some_and(|b| b.kind == crate::building::BuildingKind::Prison)
            })
    }

    /// Whether a prison stands on the map (`IS_PRISON_ON_LEVEL`, the Lightning execution).
    pub fn prison_on_level(&self) -> bool {
        self.buildings
            .iter()
            .any(|b| b.kind == crate::building::BuildingKind::Prison)
    }

    /// Each tick, each prisoner paces her prison: a wait of 16-47 turns, then a stroll to another point of its
    /// floor (same section). One knocked out of it (`go_idle`) takes it up again with a wait.
    pub(crate) fn tend_prisoners(&mut self) {
        for i in 0..self.units.len() {
            if !self.imprisoned(i) || !self.units[i].is_alive() {
                continue;
            }
            let pace = match self.units[i].action {
                Action::Imprisoned {
                    pace: Pace::Waiting(mut left),
                } => {
                    if left.tick() {
                        let (rx, rz) = (self.rng.next_u32(), self.rng.next_u32());
                        let prison = self.units[i].inside.and_then(|x| self.building(x.building));
                        prison.map_or(Pace::Waiting(left), |p| {
                            Pace::Strolling(pace_point(p, rx, rz))
                        })
                    } else {
                        Pace::Waiting(left)
                    }
                }
                Action::Imprisoned {
                    pace: Pace::Strolling(to),
                } => {
                    let speed = self.units[i].speed;
                    if self.units[i].stroll_towards(to, speed) {
                        Pace::Waiting(pace_wait(self.rng.next_u32()))
                    } else {
                        Pace::Strolling(to)
                    }
                }
                Action::Idle => Pace::Waiting(pace_wait(self.rng.next_u32())),
                _ => continue,
            };
            self.units[i].action = Action::Imprisoned { pace };
        }
    }

    /// The prison `building` goes: its imprisoned shaman walks out to its door and stands `FREED` turns, her
    /// braves around kneeling, before she is free (same section).
    pub(crate) fn free_prisoners(&mut self, building: crate::building::BuildingId) {
        let Some(door) = self.building(building).map(|b| b.door()) else {
            return;
        };
        for i in 0..self.units.len() {
            if self.imprisoned(i)
                && self.units[i]
                    .inside
                    .is_some_and(|inside| inside.building == building)
            {
                let u = &mut self.units[i];
                u.inside = None;
                u.action = crate::unit::Action::Freed {
                    door: Some(door),
                    left: crate::time::Countdown::new(FREED),
                };
            }
        }
    }

    /// While a prison stands, a Lightning cast by `caster` kills every imprisoned shaman of another tribe, wherever
    /// it lands (same section: the original kills the local player's; ours, with no local player in the
    /// simulation, any tribe's but the caster's).
    pub(crate) fn lightning_executes(&mut self, caster: TribeId) {
        if !self.prison_on_level() {
            return;
        }
        let victims: Vec<crate::unit::UnitId> = (0..self.units.len())
            .filter(|&i| self.imprisoned(i) && self.units[i].owner != caster)
            .map(|i| self.units[i].id)
            .collect();
        for id in victims {
            self.damage(
                id,
                u16::MAX,
                crate::effect::DamageKind::Lightning,
                Some(caster.into()),
            );
        }
    }

    /// `player`'s shaman is `locked`: inside a vault, tumbling or lifted. Never a Ghost Army copy
    /// (docs/plans/ghost.md).
    pub fn shaman_locked(&self, player: TribeId) -> bool {
        self.units
            .iter()
            .position(|u| u.owner == player && u.kind == UnitKind::Shaman && !u.statuses.ghost)
            .is_some_and(|i| self.locked(i))
    }

    /// Each tick, each vault: on `gauge::RHYTHM`'s ticks its gauge rises while its shaman prays at the
    /// door or is inside, and drains otherwise; full, she walks in; at its middle she gets the reward
    /// (kept in `granted`, given to the level's books) and walks out by the door.
    pub(crate) fn tend_vaults(&mut self) {
        let update = crate::gauge::RHYTHM.fires(self.now, 0);
        for k in 0..self.buildings.len() {
            let Some(vault) = self.buildings[k].vault else {
                continue;
            };
            let b = &self.buildings[k];
            let (site, id, door) = ((b.x, b.z), b.id, b.door());
            let at = WorshipAt::Vault { corner: site };
            let middle = b.centre();
            let praying = self
                .units
                .iter()
                .position(|u| u.is_alive() && u.action == Action::Worshipping { at });
            let inside = self
                .units
                .iter()
                .position(|u| u.is_alive() && u.inside.is_some_and(|ins| ins.building == id));
            let mut vault = vault;
            vault.tick((praying.is_some() || inside.is_some()) as u16, update);
            match (praying, inside) {
                (Some(i), None) if vault.is_full() => {
                    self.units[i].enter(Inside { building: id, door }, middle)
                }
                (_, Some(i))
                    if self.units[i].action == Action::Idle
                        && near(self.units[i].x, self.units[i].z, middle) =>
                {
                    if let Some(reward) = vault.grant()
                        && let Some(owner) = self.units[i].owner.tribe()
                    {
                        let _ = self.discover(owner, reward, middle);
                    }
                    self.units[i].start(Order::MoveTo {
                        x: door.0,
                        z: door.1,
                    });
                }
                _ => {}
            }
            self.buildings[k].vault = Some(vault);
        }
    }

    /// `reward` goes to tribe `owner`: kept in `granted` and made available in its books or added to its mana.
    /// The ground it reshaped at once, if any.
    pub(crate) fn give(&mut self, owner: TribeId, reward: Reward) -> Option<DirtyRect> {
        self.granted.push((owner, reward));
        let i = owner.as_usize();
        match reward {
            Reward::Spell(kind) => {
                if let Some(book) = self.tribe_state.get_mut(i).map(|t| &mut t.spells) {
                    book.learn(kind);
                }
            }
            Reward::Building(kind) => {
                if let Some(book) = self.tribe_state.get_mut(i).map(|t| &mut t.buildings) {
                    book.set(kind, BuildAvailability::Available);
                }
            }
            Reward::OneShot(kind) => {
                if let Some(book) = self.tribe_state.get_mut(i).map(|t| &mut t.spells) {
                    one_more_shot(book, kind);
                }
            }
            Reward::OneShotBuilding(kind) => {
                if let Some(book) = self.tribe_state.get_mut(i).map(|t| &mut t.buildings) {
                    book.give_once(kind);
                }
            }
            Reward::Mana(n) => {
                let delay = crate::mana::reservoir_delay(self.multiplayer);
                if let Some(pool) = self.tribe_state.get_mut(i).map(|t| &mut t.mana) {
                    pool.give_delayed(Mana(n), delay);
                }
            }
            Reward::RevealFog { cell } => {
                if let Some(fog) = self.fog.as_mut() {
                    fog.reveal_area(owner, cell);
                }
            }
            Reward::Cast(spell) => return self.release(owner, spell),
            Reward::Teleport { to } => self.teleport_shaman(owner, to),
            Reward::WakeTotem { at } => {
                let cell = |p: (u16, u16)| (p.0 / 512, p.1 / 512);
                let rises = self.now.to_wire() >= crate::totem::RISE_FROM_TICK;
                for t in self
                    .totems
                    .iter_mut()
                    .filter(|t| t.dormant && cell((t.x, t.z)) == cell(at))
                {
                    t.dormant = false;
                    t.rising = rises.then(|| crate::totem::Rise::of(t.kind));
                }
            }
            Reward::Person {
                kind,
                owner: of,
                at,
            } => {
                self.spawn(of.unwrap_or(Owner::Tribe(owner)), kind, at);
            }
            Reward::PlaceBuilding {
                kind,
                owner: of,
                at,
                facing,
            } => {
                self.add_building(crate::building::Building::new(
                    kind,
                    of.unwrap_or(Owner::Tribe(owner)),
                    at.0,
                    at.1,
                    facing,
                ));
                self.update_walls();
            }
            Reward::Vehicle {
                kind,
                owner: of,
                at,
            } => {
                self.add_vehicle(crate::vehicle::Vehicle::new(
                    kind,
                    of.unwrap_or(Owner::Tribe(owner)),
                    at,
                    crate::angle::Angle::ZERO,
                ));
            }
            Reward::StatueAngel { at } => self.release_statue_angel(owner, at),
            Reward::FillSpells => {
                let computer = self.tribes.is_computer(owner);
                if let Some(t) = self.tribe_state.get_mut(i) {
                    if computer {
                        t.mana.bank = crate::mana::MAX_MANA;
                    } else {
                        t.spells.fill();
                    }
                }
            }
            Reward::BurnCell { cell } => {
                // Once, as it is released [guess: how long the effect stays burning its cell is not traced].
                if self.flammable(cell) {
                    self.burn_cell_at(cell);
                }
            }
            Reward::Explosion { at } => {
                self.add_effect(crate::effect::Effect::new(
                    owner,
                    at,
                    crate::time::Countdown::new(crate::blast::EXPLOSION_2_TICKS),
                    crate::effect::EffectKind::Explosion,
                ));
            }
            Reward::Unhandled { .. } => {}
        }
        None
    }
}

/// One more cast of `kind` in `book`, unless it is known already.
pub fn one_more_shot(book: &mut SpellBook, kind: SpellKind) {
    let shots = match book
        .slots
        .iter()
        .find(|s| s.kind == kind)
        .map(|s| s.availability)
    {
        Some(Availability::Known | Availability::Unlimited) => return,
        Some(Availability::Provided { shots }) => shots.saturating_add(1),
        _ => 1,
    };
    book.set(kind, Availability::Provided { shots });
}

impl GameMap {
    /// A totem's teleport (worship.md "Gifts"): the tribe's shaman leaves any vehicle and is at `to` at once; no cast
    /// jump an order could cancel.
    pub(crate) fn teleport_shaman(&mut self, owner: TribeId, to: (u16, u16)) {
        let Some(shaman) = self.shaman_of(owner).map(|u| u.id) else {
            return;
        };
        let vehicle = self.unit(shaman).and_then(|u| u.aboard);
        if let Some(v) = vehicle.and_then(|v| self.vehicles.get_mut(v)) {
            v.passengers.retain(|&p| p != shaman);
        }
        let terrain = &self.terrain;
        if let Some(u) = self.units.iter_mut().find(|u| u.id == shaman) {
            u.teleport(to, terrain);
        }
    }
}

fn near(x: u16, z: u16, to: (u16, u16)) -> bool {
    torus_delta(x, to.0).abs() <= MIDDLE && torus_delta(z, to.1).abs() <= MIDDLE
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tribes::Owner;
    use crate::vault::{CLOSE_TICKS, OPEN_TICKS, VaultPhase};

    #[test]
    fn a_reward_goes_to_its_tribe_only() {
        let mut map = GameMap::sandbox_worship();
        map.give(TribeId::Red, Reward::Spell(SpellKind::Volcano));
        map.give(TribeId::Red, Reward::Mana(500));
        let volcano = |p: usize| {
            map.tribe_state[p]
                .spells
                .slot(SpellKind::Volcano)
                .unwrap()
                .availability
        };
        assert_eq!(
            (volcano(0), volcano(1)),
            (Availability::Provided { shots: 1 }, Availability::Known)
        );
        assert_eq!(
            (
                map.tribe_state[0].mana.reservoir.held,
                map.tribe_state[1].mana.reservoir.held
            ),
            (Mana::ZERO, Mana(500)),
            "through the reservoir"
        );
    }

    #[test]
    fn pray_at_head_sends_the_nearest_people_allowed_there() {
        let mut map = GameMap::sandbox_worship();
        let pole = map.totems.iter().position(|t| !t.shaman_only).unwrap();
        let cell = |t: &crate::totem::Totem| ((t.x / 512) as u8, (t.z / 512) as u8);
        let mut markers = [(0u8, 0u8); pop3_format::header::MARKERS];
        markers[11] = cell(&map.totems[pole]);
        markers[12] = cell(map.totems.iter().find(|t| t.shaman_only).unwrap());
        map.markers = Some(markers);
        map.ai_pray_at_head(TribeId::Blue, 2, 11);
        let going = |m: &GameMap| {
            m.units
                .iter()
                .filter(|u| {
                    u.owner == TribeId::Blue
                        && matches!(
                            u.action,
                            Action::Walking { .. } | Action::Worshipping { .. }
                        )
                })
                .count()
        };
        assert_eq!(going(&map), 2);
        map.ai_pray_at_head(TribeId::Blue, 1, 12);
        assert!(
            matches!(
                map.shaman_of(TribeId::Blue).unwrap().action,
                Action::Walking { .. } | Action::Worshipping { .. }
            ),
            "a shaman-only head: the shaman"
        );
        map.ai_pray_at_head(TribeId::Blue, 1, 99);
    }

    fn sandbox() -> (GameMap, usize, UnitId) {
        let map = GameMap::sandbox_worship();
        let vault = map
            .buildings
            .iter()
            .position(|b| b.kind == BuildingKind::Vault)
            .unwrap();
        let shaman = map.shaman_of(TribeId::Blue).unwrap().id;
        (map, vault, shaman)
    }

    fn phase(map: &GameMap, vault: usize) -> VaultPhase {
        map.buildings[vault].vault.unwrap().phase
    }

    fn send(map: &mut GameMap, shaman: UnitId, vault: usize) {
        for c in map.worship_orders(TribeId::Blue, &[shaman], vault) {
            map.apply(&c);
        }
    }

    #[test]
    fn the_shaman_prays_goes_in_gets_the_reward_and_comes_out() {
        let (mut map, vault, shaman) = sandbox();
        send(&mut map, shaman, vault);
        let s = map.units.iter().position(|u| u.id == shaman).unwrap();
        let praying = (0..600).find(|_| {
            map.tick();
            matches!(map.units[s].action, Action::Worshipping { .. })
        });
        assert!(praying.is_some(), "at the door, praying");
        let slot = map
            .people_slots(crate::occupancy::Holder::Building(vault))
            .unwrap();
        assert_eq!(
            slot.filled,
            vec![shaman],
            "her place in the tooltip while she prays"
        );
        let granted = (0..1000).find(|_| {
            map.tick();
            !map.granted.is_empty()
        });
        assert!(granted.is_some(), "the gauge filled, she walked in");
        assert_eq!(
            map.granted,
            vec![(TribeId::Blue, Reward::Building(BuildingKind::Temple))]
        );
        let out = (0..(OPEN_TICKS + CLOSE_TICKS).get() as usize).find(|_| {
            map.tick();
            map.units[s].inside.is_none()
        });
        assert!(
            out.is_some_and(|t| t < OPEN_TICKS.get() as usize),
            "out by the door before it starts closing: {out:?}"
        );
        (0..(OPEN_TICKS + CLOSE_TICKS).get() as usize).for_each(|_| {
            map.tick();
        });
        assert_eq!(phase(&map, vault), VaultPhase::Spent);
        assert_eq!(map.granted.len(), 1, "once");
        send(&mut map, shaman, vault);
        map.tick();
        assert!(
            !matches!(map.units[s].action, Action::Walking { .. }),
            "spent: she does not go back"
        );
    }

    #[test]
    fn leaving_drains_the_gauge() {
        let (mut map, vault, shaman) = sandbox();
        send(&mut map, shaman, vault);
        let s = map.units.iter().position(|u| u.id == shaman).unwrap();
        (0..600).find(|_| {
            map.tick();
            matches!(phase(&map, vault), VaultPhase::Praying { progress } if progress == 10)
        });
        let (x, z) = (map.units[s].x, map.units[s].z.wrapping_sub(1024));
        map.apply(&Command::OrderUnit {
            player: TribeId::Blue,
            unit: shaman,
            order: Order::MoveTo { x, z },
        });
        for _ in 0..4 {
            map.tick();
        }
        assert!(
            matches!(phase(&map, vault), VaultPhase::Praying { progress } if progress < 10),
            "drains once she left"
        );
    }

    #[test]
    fn no_order_reaches_her_inside() {
        let (mut map, vault, shaman) = sandbox();
        send(&mut map, shaman, vault);
        let s = map.units.iter().position(|u| u.id == shaman).unwrap();
        (0..1000).find(|_| {
            map.tick();
            map.locked(s)
        });
        assert!(map.locked(s), "walking in");
        let before = map.units[s].action;
        map.apply(&Command::OrderUnit {
            player: TribeId::Blue,
            unit: shaman,
            order: Order::Stop,
        });
        map.apply(&Command::Order {
            player: TribeId::Blue,
            order: Order::Cast,
        });
        assert_eq!(map.units[s].action, before, "ignored");
    }

    fn braves(map: &GameMap, n: usize) -> Vec<UnitId> {
        map.units
            .iter()
            .filter(|u| u.kind == UnitKind::Brave && u.owner == Owner::Tribe(TribeId::Blue))
            .take(n)
            .map(|u| u.id)
            .collect()
    }

    fn pray_at(map: &mut GameMap, units: &[UnitId], totem: usize) {
        for c in map.totem_orders(TribeId::Blue, units, totem) {
            map.apply(&c);
        }
    }

    fn totem_of(map: &GameMap, prayers: u16, shaman_only: bool) -> usize {
        map.totems
            .iter()
            .position(|t| t.prayers == prayers && t.shaman_only == shaman_only)
            .unwrap()
    }

    #[test]
    fn eight_braves_fill_a_totem_of_eight_and_get_its_gift() {
        let mut map = GameMap::sandbox_worship();
        let head = totem_of(&map, 8, false);
        let gift = map.totems[head].gifts[0];
        let eight = braves(&map, 8);
        pray_at(&mut map, &eight, head);
        let done = (0..1500).find(|_| {
            map.tick();
            map.totems[head].given > 0
        });
        assert!(done.is_some(), "filled");
        assert_eq!(
            (map.totems[head].given, map.totems[head].gauges[0]),
            (1, 0),
            "given once, its gauge starts again"
        );
        (0..80).for_each(|_| {
            map.tick();
        });
        assert_eq!(
            map.granted,
            vec![(TribeId::Blue, gift)],
            "landed once its cinematic arrived"
        );
    }

    /// Prays 8 braves at the totem of 8 until it gives; the ticks it took.
    fn fill(map: &mut GameMap, head: usize) -> Option<usize> {
        let eight = braves(map, 8);
        pray_at(map, &eight, head);
        let given = map.totems[head].given;
        (0..3000).find(|_| {
            map.tick();
            map.totems[head].given > given
        })
    }

    #[test]
    fn a_first_gift_lengthens_the_prayer_by_a_quarter_of_inactive_time_once() {
        let mut map = GameMap::sandbox_worship();
        let head = totem_of(&map, 8, false);
        let t = &mut map.totems[head];
        (t.occurrences, t.inactive_time, t.pray_time) = (0, 40, 20);
        assert!(fill(&mut map, head).is_some());
        assert_eq!(map.totems[head].pray_time, 30, "20 + 40 / 4");
        assert!(fill(&mut map, head).is_some());
        assert_eq!(map.totems[head].pray_time, 30, "the first time only");
        let level = crate::totem::Totem::new(crate::totem::TotemKind::Pole(0), (0, 0));
        assert_eq!(level.inactive_time, crate::totem::TRIGGER_REACTIVE);
    }

    #[test]
    fn negative_occurrences_give_once_then_stay_disabled_and_never_sink() {
        let mut map = GameMap::sandbox_worship();
        let head = totem_of(&map, 8, false);
        let t = &mut map.totems[head];
        (t.occurrences, t.disabled_after, t.pray_time) = (1, true, 10);
        assert!(fill(&mut map, head).is_some());
        map.run(crate::time::Ticks::new(800));
        let t = &map.totems[head];
        assert!(t.is_exhausted() && !t.sinks() && !t.is_gone());
        assert!(
            map.totem_orders(TribeId::Blue, &braves(&map, 8), head)
                .is_empty()
        );
    }

    #[test]
    fn a_shamans_trigger_gives_fifty_turns_after_its_gauge_fills() {
        let mut map = GameMap::sandbox_worship();
        let head = totem_of(&map, 8, false);
        let t = &mut map.totems[head];
        (t.delayed, t.pray_time) = (true, 10);
        let eight = braves(&map, 8);
        pray_at(&mut map, &eight, head);
        let filled = (0..3000).find(|_| {
            map.tick();
            map.totems[head].firing.is_some()
        });
        assert!(filled.is_some());
        assert_eq!(map.totems[head].given, 0, "not yet");
        map.run(crate::time::Ticks::new(crate::totem::FIRE_DELAY.get() - 1));
        assert_eq!(map.totems[head].given, 0);
        map.tick();
        assert_eq!(map.totems[head].given, 1, "50 turns on");
        assert!(map.totems[head].firing.is_none());
    }

    #[test]
    fn a_walk_in_totem_fires_on_presence_without_prayer() {
        let mut map = GameMap::sandbox_worship();
        let head = totem_of(&map, 8, false);
        let t = &mut map.totems[head];
        (t.walk_in, t.radius) = (true, 1);
        let (x, z) = (t.x, t.z);
        map.run(crate::time::Ticks::new(8));
        assert_eq!(map.totems[head].given, 0, "nobody there");
        let one = braves(&map, 1)[0];
        let u = map.unit_mut(one).unwrap();
        (u.x, u.z) = (x.wrapping_add(512), z);
        map.run(crate::time::Ticks::new(4));
        assert_eq!(map.totems[head].given, 1, "standing there is enough");
        assert_eq!(
            map.totems[head].pray_time,
            crate::totem::DEFAULT_PRAY_TIME,
            "no lengthening"
        );
    }

    #[test]
    fn the_first_count_and_a_waiting_one_takes_a_leavers_place() {
        let mut map = GameMap::sandbox_worship();
        let pole = totem_of(&map, 2, false);
        let all = braves(&map, 5);
        pray_at(&mut map, &all, pole);
        (0..600).find(|_| {
            map.tick();
            map.totems[pole].queue.len() == 5
        });
        let counted = map
            .people_slots(crate::occupancy::Holder::Totem(pole))
            .unwrap()
            .filled;
        assert_eq!(counted.len(), 2, "two of five count");
        assert_eq!(
            counted,
            map.totems[pole].queue[..2].to_vec(),
            "the first to start"
        );
        let leaver = counted[0];
        let u = map.units.iter().find(|u| u.id == leaver).unwrap();
        let (x, z) = (u.x, u.z.wrapping_add(2048));
        map.apply(&Command::OrderUnit {
            player: TribeId::Blue,
            unit: leaver,
            order: Order::MoveTo { x, z },
        });
        map.tick();
        let now = map
            .people_slots(crate::occupancy::Holder::Totem(pole))
            .unwrap()
            .filled;
        assert_eq!(now.len(), 2, "still two counted");
        assert!(!now.contains(&leaver));
    }

    #[test]
    fn a_lone_prayer_fills_slowly_and_nobody_drains_it() {
        let mut map = GameMap::sandbox_worship();
        let head = totem_of(&map, 8, false);
        let one = braves(&map, 1);
        pray_at(&mut map, &one, head);
        (0..600).find(|_| {
            map.tick();
            !map.totems[head].queue.is_empty()
        });
        let before = map.totems[head].gauges[0];
        // The gauge only moves on `gauge::RHYTHM`'s ticks (every 4): any 4 consecutive ticks cross exactly one.
        map.run(crate::time::Ticks::new(4));
        assert_eq!(
            map.totems[head].gauges[0] - before,
            crate::gauge::gain(1, 8),
            "1 of 8: the soft curve"
        );
        let id = map.totems[head].queue[0];
        map.apply(&Command::OrderUnit {
            player: TribeId::Blue,
            unit: id,
            order: Order::Stop,
        });
        let held = map.totems[head].gauges[0];
        map.run(crate::time::Ticks::new(4));
        assert_eq!(
            map.totems[head].gauges[0],
            held.saturating_sub(crate::gauge::unit(8))
        );
    }

    #[test]
    fn a_shaman_only_totem_takes_only_her() {
        let map = GameMap::sandbox_worship();
        let pole = totem_of(&map, 1, true);
        let shaman = map.shaman_of(TribeId::Blue).unwrap().id;
        assert!(
            map.totem_orders(TribeId::Blue, &braves(&map, 3), pole)
                .is_empty()
        );
        assert_eq!(map.totem_orders(TribeId::Blue, &[shaman], pole).len(), 1);
        assert_eq!(
            map.totem_at((map.totems[pole].x + 100, map.totems[pole].z)),
            Some(pole)
        );
    }

    #[test]
    fn a_land_bridge_gift_raises_the_bridge_for_the_tribe() {
        let mut map = GameMap::sandbox_worship();
        let s = map.shaman_of(TribeId::Blue).unwrap();
        let from = ((s.x / 512) as i32, (s.z / 512) as i32);
        let to = (from.0 + 6, from.1);
        let _ = map.give(
            TribeId::Blue,
            crate::building::Reward::Cast(crate::spell::Spell::LandBridge { from, to }),
        );
        let bridge = map.effects.iter().find_map(|(_, e)| match e.kind {
            crate::effect::EffectKind::LandBridge(ref b) => Some((e.owner, b.from, b.to)),
            _ => None,
        });
        assert_eq!(
            bridge,
            Some((crate::tribes::Owner::Tribe(TribeId::Blue), from, to))
        );
    }

    #[test]
    fn head_trigger_count_is_the_gifts_left_at_a_totem_or_vault() {
        let (mut map, vault, _) = sandbox();
        let k = totem_of(&map, 1, false);
        map.totems[k].occurrences = 4;
        map.totems[k].given = 1;
        let at = (map.totems[k].x, map.totems[k].z);
        assert_eq!(map.head_triggers_left(at), 3);
        let door = (map.buildings[vault].x, map.buildings[vault].z);
        assert_eq!(map.head_triggers_left(door), 1, "a vault not granted yet");
        map.buildings[vault].vault.as_mut().unwrap().phase = VaultPhase::Spent;
        assert_eq!(map.head_triggers_left(door), 0);
        assert_eq!(
            map.head_triggers_left((door.0.wrapping_add(20_000), door.1)),
            0,
            "nothing there"
        );
    }

    #[test]
    fn head_trigger_count_of_a_trigger_thing_is_its_firings_left_and_negative_once_disabled() {
        use crate::trigger::LevelTrigger;
        let (mut map, _, _) = sandbox();
        let at = (40 * 512 + 100, 40 * 512 + 100);
        let mut t = LevelTrigger::scripted((40, 40), crate::tribes::Owner::Wild, Vec::new(), 3);
        t.fired = 1;
        map.triggers.push(t.clone());
        assert_eq!(map.head_triggers_left(at), 2);
        map.triggers.last_mut().unwrap().occurrences = 0;
        assert_eq!(map.head_triggers_left(at), 0, "no limit");
        map.triggers.last_mut().unwrap().enabled = false;
        assert_eq!(map.head_triggers_left(at), DISABLED);
    }

    #[test]
    fn a_dormant_totem_hides_until_a_gift_wakes_it() {
        let mut map = GameMap::sandbox_worship();
        let k = totem_of(&map, 1, false);
        map.totems[k].dormant = true;
        let (x, z) = (map.totems[k].x, map.totems[k].z);
        let braves = braves(&map, 1);
        assert_eq!(map.totem_at((x, z)), None, "nothing to see");
        assert!(
            map.totem_orders(TribeId::Blue, &braves, k).is_empty(),
            "nothing to pray at"
        );
        let _ = map.give(
            TribeId::Blue,
            crate::building::Reward::WakeTotem {
                at: (x + 100, z + 100),
            },
        );
        assert_eq!(map.totem_at((x, z)), Some(k), "risen");
        assert!(!map.totem_orders(TribeId::Blue, &braves, k).is_empty());
    }

    #[test]
    fn a_totem_woken_once_the_level_runs_can_be_prayed_at_while_it_rises() {
        let mut map = GameMap::sandbox_worship();
        let k = totem_of(&map, 1, false);
        map.totems[k].dormant = true;
        map.now = crate::time::Tick::from_wire(crate::totem::RISE_FROM_TICK);
        let (x, z) = (map.totems[k].x, map.totems[k].z);
        let braves = braves(&map, 1);
        let _ = map.give(
            TribeId::Blue,
            crate::building::Reward::WakeTotem { at: (x, z) },
        );
        let rise = map.totems[k].rising.expect("rising");
        assert_eq!(map.totem_at((x, z)), Some(k), "seen coming up");
        assert!(
            !map.totem_orders(TribeId::Blue, &braves, k).is_empty(),
            "prayed at while it rises"
        );
        let ticks =
            rise.wait.left().get() + rise.depth.div_ceil(crate::totem::RISE_PER_TICK) as u32;
        for _ in 1..ticks {
            map.tend_totems();
        }
        assert!(map.totems[k].rising.is_some_and(|r| r.depth > 0));
        map.tend_totems();
        assert!(map.totems[k].is_up());
    }

    #[test]
    fn a_moving_head_wears_the_buildings_round_it_and_its_rise_ends_burning_and_clearing() {
        let mut map = GameMap::bare(
            "head-damage",
            crate::terrain::Heightmap::new(128),
            Vec::new(),
        );
        let at = (64 * 512 + 256, 64 * 512 + 256);
        map.add_totem(crate::totem::Totem::new(
            crate::totem::TotemKind::StoneHead,
            at,
        ));
        let hut = crate::building::Building::new(
            BuildingKind::Hut { size: 1 },
            Owner::Tribe(TribeId::Red),
            65 * 512,
            64 * 512,
            0,
        );
        let hut = map.add_building(hut);
        map.update_walls();
        let cells = map
            .head_cells(0)
            .into_iter()
            .filter(|&c| map.walls.at(c) == Some(hut))
            .count() as u16;
        assert!(cells > 0, "the hut stands on the head's 3 x 3");
        map.head_shake(0);
        let limit = crate::wreck::wear_limit(BuildingKind::Hut { size: 1 }).unwrap();
        assert_eq!(
            map.building(hut).unwrap().wear,
            cells * (limit / 4),
            "a quarter per cell"
        );
        map.trees.push(crate::tree::Tree::new((63, 63), 0, 3));
        map.head_risen(0);
        assert!(
            map.trees.last().unwrap().burning.is_some(),
            "its trees alight"
        );
        assert!(
            map.building(hut).unwrap().wear >= limit,
            "a full limit at the end"
        );
    }

    #[test]
    fn people_vehicles_and_buildings_given_appear_for_the_tribe_unless_the_level_owns_them() {
        let mut map = GameMap::sandbox_worship();
        let s = map.shaman_of(TribeId::Blue).map(|s| (s.x, s.z)).unwrap();
        let at = (s.0 + 2048, s.1);
        let (units, vehicles, buildings) = (
            map.units.len(),
            map.vehicles.iter().count(),
            map.buildings.len(),
        );
        let _ = map.give(
            TribeId::Blue,
            crate::building::Reward::Person {
                kind: UnitKind::Warrior,
                owner: None,
                at,
            },
        );
        let _ = map.give(
            TribeId::Blue,
            crate::building::Reward::Person {
                kind: UnitKind::Wildman,
                owner: Some(Owner::Wild),
                at,
            },
        );
        let _ = map.give(
            TribeId::Blue,
            crate::building::Reward::Vehicle {
                kind: crate::vehicle::VehicleKind::Boat,
                owner: None,
                at,
            },
        );
        let _ = map.give(
            TribeId::Blue,
            crate::building::Reward::PlaceBuilding {
                kind: crate::building::BuildingKind::DrumTower,
                owner: None,
                at: (s.0, s.1 + 4096),
                facing: 0,
            },
        );
        assert_eq!(map.units.len(), units + 2);
        assert!(
            map.units.iter().any(|u| u.kind == UnitKind::Warrior
                && u.owner == TribeId::Blue
                && (u.x, u.z) == at)
        );
        assert!(
            map.units
                .iter()
                .any(|u| u.kind == UnitKind::Wildman && u.owner == Owner::Wild)
        );
        assert_eq!(map.vehicles.iter().count(), vehicles + 1);
        assert_eq!(map.buildings.len(), buildings + 1);
    }

    #[test]
    fn a_fill_gift_charges_every_known_spell_or_fills_a_computer_bank() {
        let mut map = GameMap::sandbox_worship();
        map.tribe_state[0].spells.empty();
        let _ = map.give(TribeId::Blue, crate::building::Reward::FillSpells);
        assert!(
            map.tribe_state[0]
                .spells
                .slots
                .iter()
                .filter(|s| s.availability == Availability::Known)
                .all(|s| s.charges == s.stats.max_charges)
        );
        map.tribes = crate::tribes::Tribes::from_owners([TribeId::Blue, TribeId::Red])
            .with_ai_scripts([0, 1, 0, 0]);
        map.tribe_state[1].mana.bank = Mana(0);
        let _ = map.give(TribeId::Red, crate::building::Reward::FillSpells);
        assert_eq!(map.tribe_state[1].mana.bank, crate::mana::MAX_MANA);
    }

    #[test]
    fn burn_cell_and_explosion_gifts() {
        let mut map = GameMap::sandbox_worship();
        map.trees.push(crate::tree::Tree::new((40, 40), 0, 3));
        let tree = map.trees.len() - 1;
        let cell = map.trees[tree].cell();
        let _ = map.give(TribeId::Blue, crate::building::Reward::BurnCell { cell });
        assert!(map.trees[tree].burning.is_some(), "its tree alight");
        let before = map.effects.len();
        let _ = map.give(
            TribeId::Blue,
            crate::building::Reward::Explosion { at: (5000, 5000) },
        );
        assert_eq!(map.effects.len(), before + 1);
    }

    #[test]
    fn a_teleport_gift_moves_the_tribes_shaman() {
        let mut map = GameMap::sandbox_worship();
        let s = map.shaman_of(TribeId::Blue).map(|s| (s.x, s.z)).unwrap();
        let to = (s.0 + 3 * 512, s.1);
        let _ = map.give(TribeId::Blue, crate::building::Reward::Teleport { to });
        map.run(crate::time::Ticks::secs(3));
        let s = map.shaman_of(TribeId::Blue).unwrap();
        assert!(
            crate::unit::torus_delta(s.x, to.0).abs() < 512
                && crate::unit::torus_delta(s.z, to.1).abs() < 512,
            "she is there"
        );
    }

    #[test]
    fn a_teleport_gift_is_not_undone_by_an_order_given_right_after() {
        let mut map = GameMap::sandbox_worship();
        let s = map
            .shaman_of(TribeId::Blue)
            .map(|s| (s.x, s.z, s.id))
            .unwrap();
        let to = (s.0 + 3 * 512, s.1);
        let _ = map.give(TribeId::Blue, crate::building::Reward::Teleport { to });
        map.apply(&Command::OrderUnit {
            player: TribeId::Blue,
            unit: s.2,
            order: Order::MoveTo {
                x: s.0,
                z: s.1 + 512,
            },
        });
        let u = map.unit(s.2).unwrap();
        assert_eq!((u.x, u.z), to, "already there");
    }

    #[test]
    fn a_teleport_gift_takes_the_shaman_off_her_vehicle() {
        let mut map = GameMap::sandbox_worship();
        let s = map
            .shaman_of(TribeId::Blue)
            .map(|s| (s.x, s.z, s.id))
            .unwrap();
        let v = map.add_vehicle(crate::vehicle::Vehicle::new(
            crate::vehicle::VehicleKind::Balloon,
            TribeId::Blue,
            (s.0, s.1),
            crate::angle::Angle::ZERO,
        ));
        map.vehicles.get_mut(v).unwrap().seat(s.2, TribeId::Blue);
        map.unit_mut(s.2).unwrap().aboard = Some(v);
        let to = (s.0 + 3 * 512, s.1);
        let _ = map.give(TribeId::Blue, crate::building::Reward::Teleport { to });
        let u = map.unit(s.2).unwrap();
        assert_eq!(((u.x, u.z), u.aboard), (to, None));
        assert!(
            !map.vehicle(v).unwrap().passengers.contains(&s.2),
            "her seat is free"
        );
    }

    #[test]
    fn a_removed_head_has_nothing_left_and_sinks_at_once() {
        let mut map = GameMap::sandbox_worship();
        let at = (map.totems[0].x, map.totems[0].z);
        map.totems[0].occurrences = 4;
        assert_eq!(map.head_triggers_left(at), 4);
        map.remove_head(at);
        assert_eq!(map.head_triggers_left(at), 0);
        assert!(!map.totems[0].is_gone(), "still sinking");
        assert_eq!(map.totems[0].sunk_depth(), 0);
        let ticks = map.totems[0].sink_ticks();
        map.run(crate::time::Ticks::new(ticks / 2));
        assert!(
            map.totems[0].moving() && map.totems[0].sunk_depth() > 0,
            "going down"
        );
        map.run(crate::time::Ticks::new(ticks / 2 + 2));
        assert!(map.totems[0].is_gone());
        assert_eq!(map.totems[0].given, 0, "no gift for it");
    }

    #[test]
    fn removing_a_head_again_while_it_sinks_does_not_start_it_over() {
        let mut map = GameMap::sandbox_worship();
        let at = (map.totems[0].x, map.totems[0].z);
        map.remove_head(at);
        let ticks = map.totems[0].sink_ticks();
        for _ in 0..ticks + 2 {
            map.remove_head(at);
            map.run(crate::time::Ticks::new(1));
        }
        assert!(map.totems[0].is_gone(), "a script removing it every turn");
        map.remove_head(at);
        assert!(map.totems[0].is_gone(), "gone for good");
    }

    #[test]
    fn an_exhausted_totem_sends_its_prayers_away() {
        let mut map = GameMap::sandbox_worship();
        let first = totem_of(&map, 1, false);
        let gone_id = map.totems[first].id;
        map.totems[first].occurrences = 1;
        let units = braves(&map, 3);
        pray_at(&mut map, &units, first);
        (0..1500).find(|_| {
            map.tick();
            !map.granted.is_empty()
        });
        assert!(map.totems[first].is_exhausted());
        map.tick();
        assert!(
            map.units
                .iter()
                .filter(|u| units.contains(&u.id))
                .all(|u| !matches!(u.action, Action::Worshipping { .. }))
        );
        assert!(
            map.totem_orders(TribeId::Blue, &units, first).is_empty(),
            "no more"
        );
        let (x, z) = (map.totems[first].x, map.totems[first].z);
        assert_eq!(
            map.totem_at((x, z)),
            Some(first),
            "still there while it turns and sinks"
        );
        let sink = map.totems[first].sink_ticks();
        map.run(crate::time::Ticks::new(sink + 1));
        assert_eq!(map.totem_at((x, z)), None, "sunk: gone");
        assert!(
            map.totems[first].id == gone_id && map.totems[first].is_gone(),
            "kept, flagged `is_gone`: the totems' indices stay put"
        );
        map.run(crate::time::Ticks::secs(60));
        assert!(map.totems[first].is_gone(), "sunk for good");
    }

    /// worship.md: level 23 has two totems sharing one cell, point for point. Before a totem carried a
    /// stable id, `GameMap::go_worship` resolved "which totem" by an exact-position match
    /// (`self.totems.iter().position(|t| (t.x, t.z) == site)`), which always landed on whichever of the
    /// two came first - here the shaman-only one - no matter which totem an order actually named. A
    /// follower ordered to the second, open totem would silently resolve against the first (shaman-only)
    /// one instead and never start praying.
    #[test]
    fn two_totems_sharing_one_point_are_each_reachable_by_their_own_id() {
        let mut map = GameMap::sandbox_worship();
        let point = map.shaman_of(TribeId::Blue).map(|s| (s.x, s.z)).unwrap();
        map.add_totem(crate::totem::Totem {
            shaman_only: true,
            ..crate::totem::Totem::new(crate::totem::TotemKind::Totem, point)
        });
        let open = map.add_totem(crate::totem::Totem {
            shaman_only: false,
            ..crate::totem::Totem::new(crate::totem::TotemKind::StoneHead, point)
        });
        let open_index = map.totems.iter().position(|t| t.id == open).unwrap();
        let brave = braves(&map, 1)[0];
        let cmds = map.totem_orders(TribeId::Blue, &[brave], open_index);
        assert_eq!(cmds.len(), 1, "a follower may pray at the open totem");
        for c in cmds {
            map.apply(&c);
        }
        let started = (0..600).any(|_| {
            map.tick();
            matches!(map.units.iter().find(|u| u.id == brave).unwrap().action, Action::Worshipping { at: WorshipAt::Totem { id } } if id == open)
        });
        assert!(
            started,
            "resolved to the totem it was actually ordered to, not whichever totem shares its point"
        );
    }

    /// docs/todo/worship.md "Praying": a shared-across-tribes `NumOccurences` with each tribe keeping its own gauge otherwise
    /// (`Totem::gauges`, `Totem::given`/`is_exhausted`) - confirmed already correct by this test, no fix needed.
    #[test]
    fn two_tribes_contest_a_totem_the_first_to_fill_wins_the_gift_and_both_are_swept_once_exhausted()
     {
        let mut map = GameMap::sandbox_worship();
        // Allied so the two tribes standing shoulder to shoulder at the same totem don't just fight instead - this
        // test is about the contested gauge/gift, not combat. A third, harmless, unallied tribe keeps `tribes.
        // count()` at a real multi-side match (`check_elimination` is a no-op below 2) without 0 and 1 merging
        // into the game's only side and declaring a win at the first tribe-out check.
        map.tribes = crate::tribes::Tribes::from_owners([
            crate::tribes::TribeId::Blue,
            crate::tribes::TribeId::Red,
            crate::tribes::TribeId::Yellow,
        ])
        .with_allies([0b011, 0b011, 0b100, 0]);
        // A harmless third side: a brave alone on an islet of its own across the map, too far to fight anyone.
        let (sx, sz) = map.shaman_of(TribeId::Blue).map(|s| (s.x, s.z)).unwrap();
        let far = (
            (sx as i32 / 512 + 64).rem_euclid(map.terrain.size() as i32),
            (sz as i32 / 512 + 64).rem_euclid(map.terrain.size() as i32),
        );
        map.terrain.raise(far, 3, 600);
        map.spawn(
            TribeId::Yellow,
            UnitKind::Brave,
            ((far.0 * 512 + 256) as u16, (far.1 * 512 + 256) as u16),
        );
        let first = totem_of(&map, 1, false);
        map.totems[first].occurrences = 1; // a single, shared gift to contest
        let gift = map.totems[first].gifts[0];
        let (tx, tz) = (map.totems[first].x, map.totems[first].z);
        let mine = braves(&map, 1);
        // Spawned far away, so it's naturally the slower of the two to actually start praying - its own walk
        // there is the head start that makes tribe 0's gauge unambiguously the first to reach full, rather than
        // racing two totems started at the exact same tick to the same result. Not placed right next to the
        // totem either: a stationary rival that close blocks tribe 0's own approach to it.
        let rival = map
            .spawn(TribeId::Red, UnitKind::Brave, (tx.wrapping_add(8000), tz))
            .id;
        pray_at(&mut map, &mine, first);
        for c in map.totem_orders(TribeId::Red, &[rival], first) {
            map.apply(&c);
        }
        assert!(
            (0..1500).any(|_| {
                map.tick();
                !map.granted.is_empty()
            }),
            "tribe 0 fills its own gauge first"
        );
        assert_eq!(
            map.granted,
            vec![(TribeId::Blue, gift)],
            "only the tribe that filled first gets the one shared gift"
        );
        assert!(
            map.totems[first].is_exhausted(),
            "the one gift is spent for every tribe now, not just tribe 0's own count"
        );
        map.tick();
        assert!(
            map.units
                .iter()
                .filter(|u| mine.contains(&u.id) || u.id == rival)
                .all(|u| !matches!(u.action, Action::Worshipping { .. })),
            "every tribe's prayers sent away once exhausted, including tribe 1's, which never filled its own gauge"
        );
    }

    #[test]
    fn a_one_shot_adds_a_cast_unless_known() {
        let mut book = SpellBook::new();
        one_more_shot(&mut book, SpellKind::Swarm);
        one_more_shot(&mut book, SpellKind::Swarm);
        assert_eq!(
            book.slots
                .iter()
                .find(|s| s.kind == SpellKind::Swarm)
                .unwrap()
                .availability,
            Availability::Provided { shots: 2 }
        );
        book.set(SpellKind::Blast, Availability::Known);
        one_more_shot(&mut book, SpellKind::Blast);
        assert_eq!(
            book.slots
                .iter()
                .find(|s| s.kind == SpellKind::Blast)
                .unwrap()
                .availability,
            Availability::Known
        );
    }

    #[test]
    fn only_the_shaman_worships() {
        let (map, vault, _) = sandbox();
        let brave = map
            .units
            .iter()
            .find(|u| u.kind == UnitKind::Brave)
            .unwrap()
            .id;
        assert!(
            map.worship_orders(TribeId::Blue, &[brave], vault)
                .is_empty()
        );
        assert_eq!(map.vault_at(map.buildings[vault].centre()), Some(vault));
    }
}
