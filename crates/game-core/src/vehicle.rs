//! Vehicles (docs/specs/vehicles.md, rev/vehicles.md "Vehicles"): boats sail the sea and its coast, balloons
//! fly anywhere, each carrying a few people (`Vehicle::passengers`, `Unit::aboard`). Its health is also its abandon
//! timer: one less every turn, full again every turn while it moves or carries anyone, so an empty, still vehicle
//! falls apart after `LIFE` turns. Destroyed, a boat on the water sinks and one on land explodes; a balloon rises,
//! then explodes. A boat whose cell turns to land is stranded: emptied, it keels over and explodes later.

use crate::angle::{Angle, atan2};
use crate::building::BuildingKind;
use crate::command::Command;
use crate::health::Health;
use crate::id::Id;
use crate::map::{GameMap, Lcg};
use crate::motion::{Motion, Velocity};
use crate::path::{self, Ground, Mobility, Walled};
use crate::terrain::Heightmap;
use crate::time::{Countdown, Every, Tick, Ticks};
use crate::tribes::{Owner, TribeId};
use crate::unit::is_sea;
use crate::unit::{Action, Order, Unit, UnitId, UnitKind, isqrt, torus_delta};
use pop3_format::WORLD_UNITS_PER_CELL;

pub type VehicleId = Id<Vehicle>;

/// `VEHICLE_LIFE_BOAT` / `_BALLOON` (constant.dat; the exe's default is 8000): its health, and the turns an empty,
/// still vehicle lasts.
pub const LIFE: u16 = 5000;
/// A stranded boat's health: this, plus a draw below `STRANDED_SPREAD` ("Stranded boat").
pub const STRANDED_LIFE: u16 = 160;
pub const STRANDED_SPREAD: u32 = 128;
/// Turns a vehicle waits after someone boards before it moves off ("Boarding and driving").
pub const BOARD_WAIT: Ticks = Ticks::new(7);
/// A balloon floats this high over the ground (vehicle table +0xF, rev/vehicles.md "Balloon height,
/// look-ahead and bobbing" [exe]).
pub const HOVER: u16 = 200;
/// Moving, a balloon samples only these multiples of its speed straight ahead, not under itself [exe]; still, only
/// under itself.
pub const LOOK_AHEAD: [i32; 3] = [2, 4, 6];
/// It climbs at most this much a turn and sinks at most `SINK_RATE`, landing exactly on its target [exe]: linear, no
/// easing, no minimum clearance.
pub const CLIMB_RATE: u16 = 22;
pub const SINK_RATE: u16 = 16;
/// A balloon floats this high over a building, a tree, a totem head or a reincarnation pillar (vehicle table +0xD,
/// the cell's building or "tall scenery" flag [exe]), instead of `HOVER`.
pub const HOVER_OVER_TALL: u16 = 560;
/// A balloon turned this far or more from its destination (2048 a turn) aims at a quarter of its cruise [exe].
pub const OFF_COURSE: u32 = 56;
/// A sinking boat goes down and tilts this much a turn, its tilt stopping at `SINK_TILT_MAX`, and is gone at
/// `SUNK_DEPTH` ("Life, damage and destruction").
pub const SINK_STEP: u16 = 8;
pub const SINK_TILT: i32 = 8;
pub const SINK_TILT_MAX: Angle = Angle::new(398);
pub const SUNK_DEPTH: u16 = 192;
/// A destroyed balloon climbs this much a turn and bursts at `BURST_ALTITUDE` ("Life, damage and destruction").
pub const RISE_STEP: u16 = 80;
pub const BURST_ALTITUDE: u16 = 1024;
/// A person's jump into its vehicle, or down from it, in turns: the vehicle's wait after a boarding [ours].
pub const BOARD_JUMP: Ticks = BOARD_WAIT;
/// A person gets on within this of the vehicle, per axis ("within 1-2 cells", "Boarding and driving").
pub const BOARD_REACH: u16 = 1024;
/// People get off onto walkable ground within this of the vehicle, per axis (as `BOARD_REACH`).
pub const UNLOAD_REACH: u16 = 1024;
/// How near its target, on both axes, a balloon's rider holding an attack gets off (rev/vehicles.md "Vehicle
/// passengers given an order" [exe]: within 1040 of his destination).
pub const RIDER_OFF: u16 = 1040;
/// An empty vehicle away from a resting place (`resting`) drifts to the nearest one, checked on this rhythm, at
/// this speed ("Parking and the shore": 64 turns, speed 8).
pub const DRIFT_EVERY: Every = Every::new(64);
pub const DRIFT_SPEED: u16 = 8;
/// Cruise speed of both kinds ("Driving: the driver is only a moving/stopped switch" [exe]).
pub const CRUISE: u16 = 110;
/// Setting off or speeding up, a turn: `max(speed, ACCEL_FROM) × 56/32`, up to `CRUISE` [exe, same section].
pub const ACCEL_FROM: u16 = 10;
/// Its driver stopped, a turn: `speed × 22/32`, 1 below `DECEL_FLOOR`; it stops once at 1 or less [exe, same].
pub const DECEL_FLOOR: u16 = 6;
/// A lone crew member goes for wood after this long idle in its hut ("Vehicle huts: crew and wood trips" [exe]).
pub const LONE_WAIT: u16 = 80;
/// Up to this many cells from its jetty a boat hut looks for open sea to put its boat on.
pub const LAUNCH_SEARCH: i32 = 4;
/// Boats check whether their cell turned to land on this rhythm ("Stranded boat").
pub const STRAND_EVERY: Every = Every::new(16);
/// A stranded boat keels over this much a turn, until on its side.
pub const KEEL_STEP: i32 = 8;
pub const KEEL_MAX: Angle = Angle::new(512);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum VehicleKind {
    Boat,
    /// The airship.
    Balloon,
}

impl VehicleKind {
    pub const ALL: [VehicleKind; 2] = [VehicleKind::Boat, VehicleKind::Balloon];

    /// People it carries, a hard limit (vehicle table +0x8).
    pub fn seats(self) -> u8 {
        match self {
            VehicleKind::Boat => 5,
            VehicleKind::Balloon => 2,
        }
    }

    /// Pieces of wood its hut spends on one (`WOOD_VEHICLE_BOAT1` / `_AIRSHIP_1`, constant.dat 400 / 300, a piece
    /// being 100).
    pub const fn default_wood_cost(self) -> u8 {
        match self {
            VehicleKind::Boat => 4,
            VehicleKind::Balloon => 3,
        }
    }

    /// Braves working in its hut at once [player]: no free vehicle when the hut itself finishes - only
    /// braves assigned to the hut, one of them taken aboard once a vehicle comes out.
    pub fn crew(self) -> u8 {
        match self {
            VehicleKind::Boat => 4,
            VehicleKind::Balloon => 6,
        }
    }

    pub fn mobility(self) -> Mobility {
        match self {
            VehicleKind::Boat => Mobility::Sail,
            VehicleKind::Balloon => Mobility::Fly,
        }
    }

    /// Cruise speed, world units per turn: 110 for both (rev/angel-of-death.md "Driving: the driver is only a
    /// moving/stopped switch", the vehicle profile's +0x4).
    pub fn speed(self) -> u16 {
        CRUISE
    }

    /// The vehicle a hut of `kind` makes, None for other buildings.
    pub fn made_by(kind: BuildingKind) -> Option<VehicleKind> {
        match kind {
            BuildingKind::BoatHut => Some(VehicleKind::Boat),
            BuildingKind::AirshipHut => Some(VehicleKind::Balloon),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            VehicleKind::Boat => "Boat",
            VehicleKind::Balloon => "Balloon",
        }
    }
}

/// Whether a vehicle hut with `crew` people of whom `busy` are on a trip sends one more for wood, the last one sent or
/// the crew settled in `waited` turns ago ("Vehicle huts: crew and wood trips" [exe]): one a turn while less than half
/// are gone, a lone one after `LONE_WAIT`.
pub fn sends_for_wood(crew: usize, busy: usize, waited: u16) -> bool {
    match crew {
        0 => false,
        1 => busy == 0 && waited >= LONE_WAIT,
        n => n.div_ceil(2) > busy && waited > 0,
    }
}

/// The side a stranded boat falls on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Side {
    Port,
    Starboard,
}

impl Side {
    fn sign(self) -> i32 {
        match self {
            Side::Port => -1,
            Side::Starboard => 1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum State {
    Parked,
    /// On its way to `to`.
    Moving {
        to: (u16, u16),
    },
    /// Empty, slowly on its way to a resting place at `to` (`DRIFT_SPEED`).
    Drifting {
        to: (u16, u16),
    },
    /// A destroyed boat going down, `depth` under where it floated, its bow up by `pitch`.
    Sinking {
        depth: u16,
        pitch: Angle,
    },
    /// A destroyed balloon going up, `climbed` over its hover height.
    Rising {
        climbed: u16,
    },
    /// A boat on land, keeled over to `side` by `roll`.
    Stranded {
        side: Side,
        roll: Angle,
    },
}

/// How near its driver's last destination a balloon lets a panicked driver off, on both axes (world units, [exe]).
const PANIC_ARRIVED: i32 = 1040;

/// What a vehicle's turn does to others: the map applies it (`GameMap::tend_vehicles`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum VehicleEvent {
    /// Everyone aboard is put out where it is.
    PutOut,
    /// It blows up: everyone aboard put out, a blast there, the vehicle gone.
    Exploded,
    /// Under the water: gone.
    Sunk,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Vehicle {
    pub kind: VehicleKind,
    /// The tribe the last one who boarded it counts as (a spy: his disguise), or that of the hut that made it: its
    /// colour, and whose it is for everyone else.
    pub owner: Owner,
    /// The tribe the last one who boarded it is really of: who commands it while anyone is aboard (`commander`).
    crew: Owner,
    pub x: u16,
    pub z: u16,
    /// Where it points, from +x towards +z.
    pub heading: Angle,
    /// Hull and abandon timer at once (see the module).
    pub health: Health,
    pub state: State,
    /// Who is aboard, in boarding order: the first drives.
    pub passengers: Vec<UnitId>,
    /// Turns before it moves off after a boarding.
    pub wait: Countdown,
    /// A balloon's height (terrain height units), following the ground under and ahead of it (`float_target`); None
    /// for a boat, and for a balloon until its first turn (then `HOVER` over the ground).
    pub float: Option<u16>,
    /// Its altitude when its last turn started: drawing glides from it to `altitude` (read-only for the client); None
    /// before its first turn.
    pub was_at: Option<u16>,
    /// Waypoints left to `State::Moving::to`, next one last.
    route: Vec<(u16, u16)>,
    /// Whether `route` was planned for the current trip; false: plan on its next turn (a refused step clears it, a
    /// ground change does not).
    planned: bool,
    /// World units it moves this turn (`next_speed`), 0 when not moving.
    pub speed: u16,
    /// Its driver (the first passenger) is stopped: a boat's driver throwing fire (its own speed set to 0 aboard a
    /// boat, only halved in a balloon), so the vehicle slows down and stops ("Driving" [exe]).
    pub driver_stopped: bool,
    /// Where its driver, a firewarrior whose target is out of reach, last drove it towards (`GameMap::chase`); None
    /// when it goes anywhere else.
    pub chasing: Option<(u16, u16)>,
    /// Driven home by a computer's `STATE_FETCH_FAR_VEHICLE` (`ai_fetch`): left alone by it and, unless its class is
    /// short of crews, by `STATE_FETCH_LOST_VEHICLE` (+0x92 bit 0x200, rev/vehicles.md "Vehicle marks and counts
    /// shared by tasks 18 and 19" [exe]). [guess: cleared by any later move; the original's own clears are not
    /// traced]
    #[serde(default)]
    pub brought_home: bool,
    /// Its driver's last destination: where it was last sent, or where they got on.
    #[serde(default)]
    last_to: Option<(u16, u16)>,
}

impl Vehicle {
    /// A new, empty vehicle parked at `at`.
    pub fn new(
        kind: VehicleKind,
        owner: impl Into<Owner>,
        (x, z): (u16, u16),
        heading: Angle,
    ) -> Self {
        let owner = owner.into();
        Vehicle {
            kind,
            owner,
            crew: owner,
            x,
            z,
            heading,
            health: Health::full(LIFE),
            state: State::Parked,
            passengers: Vec::new(),
            wait: Countdown::new(Ticks::ZERO),
            float: None,
            was_at: None,
            route: Vec::new(),
            planned: false,
            speed: 0,
            driver_stopped: false,
            chasing: None,
            brought_home: false,
            last_to: None,
        }
    }

    pub fn cell(&self) -> (i32, i32) {
        (
            (self.x as u32 / WORLD_UNITS_PER_CELL) as i32,
            (self.z as u32 / WORLD_UNITS_PER_CELL) as i32,
        )
    }

    /// Sinking or rising: past saving, nobody gets on.
    pub fn is_destroyed(&self) -> bool {
        matches!(self.state, State::Sinking { .. } | State::Rising { .. })
    }

    /// Seats nobody sits in.
    pub fn free_seats(&self) -> u8 {
        self.kind
            .seats()
            .saturating_sub(self.passengers.len() as u8)
    }

    /// The height its people are at: the ground (the sea's surface) under a boat, a sinking one's depth left out (drawn
    /// from its state); a balloon's `float` (`HOVER` over the ground before its first turn), never nearer the ground
    /// than `CLEARANCE`, and what a destroyed one has climbed.
    /// How high over it its passengers sit (the seat table, rev/vehicles.md "Vehicle huts: crew and wood trips",
    /// "Her height aboard" [exe, live]): a boat's 48, a balloon's 60.
    pub fn seat_height(&self) -> u16 {
        match self.kind {
            VehicleKind::Boat => 48,
            VehicleKind::Balloon => 60,
        }
    }

    pub fn altitude(&self, terrain: &Heightmap) -> u16 {
        let ground = ground_at(terrain, (self.x, self.z));
        let floating = self.float.unwrap_or(ground.saturating_add(HOVER));
        match (self.kind, self.state) {
            (VehicleKind::Boat, _) => ground,
            (VehicleKind::Balloon, State::Rising { climbed }) => floating.saturating_add(climbed),
            (VehicleKind::Balloon, _) => floating,
        }
    }

    /// The height a balloon floats towards ("Balloon height, look-ahead and bobbing" [exe]): the highest of the
    /// ground plus what it floats over there (`hover`: `HOVER`, or `HOVER_OVER_TALL`), sampled at `LOOK_AHEAD` × its
    /// speed straight ahead while it moves, under itself while it does not.
    pub fn float_target(&self, terrain: &Heightmap, hover: impl Fn((i32, i32)) -> u16) -> u16 {
        let points: Vec<(u16, u16)> = match self.speed {
            0 => vec![(self.x, self.z)],
            speed => LOOK_AHEAD
                .iter()
                .map(|&k| {
                    let (dx, dz) =
                        crate::angle::rotate((k * speed as i32, 0), self.heading.steps());
                    (
                        self.x.wrapping_add(dx as u16),
                        self.z.wrapping_add(dz as u16),
                    )
                })
                .collect(),
        };
        let cell = |p: (u16, u16)| {
            (
                (p.0 as u32 / WORLD_UNITS_PER_CELL) as i32,
                (p.1 as u32 / WORLD_UNITS_PER_CELL) as i32,
            )
        };
        points
            .into_iter()
            .map(|p| ground_at(terrain, p).saturating_add(hover(cell(p))))
            .max()
            .unwrap_or(HOVER)
    }

    /// Sets off to `to` (world units), planning its way on its next turn; nothing once destroyed or stranded.
    pub fn go(&mut self, to: (u16, u16)) {
        self.last_to = Some(to);
        if self.is_destroyed() || matches!(self.state, State::Stranded { .. }) {
            return;
        }
        self.state = State::Moving { to };
        (self.route, self.planned) = (Vec::new(), false);
        self.brought_home = false;
    }

    /// Drifts to `to` (`DRIFT_SPEED`), unless destroyed or stranded.
    pub fn drift(&mut self, to: (u16, u16)) {
        if self.is_destroyed() || matches!(self.state, State::Stranded { .. }) {
            return;
        }
        self.state = State::Drifting { to };
        (self.route, self.planned) = (Vec::new(), false);
    }

    /// Stops where it is.
    pub fn stop(&mut self) {
        if let State::Moving { .. } | State::Drifting { .. } = self.state {
            self.state = State::Parked;
            self.route.clear();
        }
    }

    /// Whether a person of tribe `owner` may get on now: a free seat, not wrecked nor stranded, and empty or already
    /// that tribe's (an empty enemy vehicle becomes the boarder's).
    pub fn welcomes(&self, owner: impl Into<Owner>) -> bool {
        !self.is_destroyed()
            && !matches!(self.state, State::Stranded { .. })
            && self.free_seats() > 0
            && (self.passengers.is_empty() || self.crew == owner.into())
    }

    /// `unit` of tribe `owner` takes a seat: the vehicle is that tribe's now and waits `BOARD_WAIT` before moving.
    pub fn seat(&mut self, unit: UnitId, owner: impl Into<Owner>) {
        let owner = owner.into();
        self.seat_as(unit, owner, owner);
    }

    /// `seat` for one of tribe `owner` counting as `apparent`: a disguised spy makes it his disguise's
    /// (rev/vehicles.md "Boarding and driving" [exe]).
    pub fn seat_as(&mut self, unit: UnitId, owner: Owner, apparent: Owner) {
        if self.passengers.is_empty() {
            self.last_to = Some((self.x, self.z));
        }
        self.passengers.push(unit);
        self.brought_home = false;
        (self.owner, self.crew) = (apparent, owner);
        self.wait = Countdown::new(BOARD_WAIT);
    }

    /// Whose orders it takes: its crew's tribe, its owner when nobody is aboard.
    pub fn commander(&self) -> Owner {
        if self.passengers.is_empty() {
            self.owner
        } else {
            self.crew
        }
    }

    /// One turn: a destroyed one sinks or rises; a boat on land strands; health goes down, full again while it moves
    /// or carries anyone; then it moves on.
    pub fn tick(
        &mut self,
        now: Tick,
        ground: &impl Ground,
        hover: impl Fn((i32, i32)) -> u16,
        rng: &mut Lcg,
    ) -> Option<VehicleEvent> {
        let terrain = ground.terrain();
        self.was_at = Some(self.altitude(terrain));
        match self.state {
            State::Sinking { depth, pitch } => {
                let depth = depth.saturating_add(SINK_STEP);
                self.state = State::Sinking {
                    depth,
                    pitch: pitch.turned(SINK_TILT).min(SINK_TILT_MAX),
                };
                return (depth >= SUNK_DEPTH).then_some(VehicleEvent::Sunk);
            }
            State::Rising { climbed } => {
                self.state = State::Rising {
                    climbed: climbed.saturating_add(RISE_STEP),
                };
                return (self.altitude(terrain) >= BURST_ALTITUDE)
                    .then_some(VehicleEvent::Exploded);
            }
            _ => {}
        }
        let on_land = !is_sea(terrain, self.cell());
        if let State::Stranded { side, roll } = self.state {
            self.state = match on_land {
                true => State::Stranded {
                    side,
                    roll: keel(roll, side),
                },
                false => State::Parked,
            };
        } else if self.kind == VehicleKind::Boat && on_land && STRAND_EVERY.fires(now, 0) {
            let side = if rng.next_u32() & 1 == 0 {
                Side::Port
            } else {
                Side::Starboard
            };
            self.health = Health::new(
                STRANDED_LIFE + (rng.next_u32() % STRANDED_SPREAD) as u16,
                LIFE,
            );
            self.state = State::Stranded {
                side,
                roll: Angle::ZERO,
            };
            self.route.clear();
            return Some(VehicleEvent::PutOut);
        }
        if self.health.damage(1) {
            return Some(self.destroyed(terrain));
        }
        if matches!(self.state, State::Moving { .. } | State::Drifting { .. })
            || !self.passengers.is_empty()
        {
            self.health.heal(LIFE);
        }
        let seated = self.wait.tick();
        match self.state {
            State::Moving { to } if seated => {
                let off = crate::angle::atan2(torus_delta(self.z, to.1), torus_delta(self.x, to.0))
                    .steps()
                    .wrapping_sub(self.heading.steps())
                    % crate::angle::TURN;
                let off_course = self.kind == VehicleKind::Balloon
                    && off.min(crate::angle::TURN - off) >= OFF_COURSE;
                let cruise = if off_course {
                    self.kind.speed() / 4
                } else {
                    self.kind.speed()
                };
                self.speed = next_speed(self.speed, !self.driver_stopped, cruise);
                if !self.driver_stopped || self.speed > 1 {
                    self.travel(to, self.speed, ground);
                }
            }
            State::Moving { .. } => {}
            State::Drifting { to } => self.travel(to, DRIFT_SPEED, ground),
            _ => {}
        }
        if !matches!(self.state, State::Moving { .. }) {
            self.speed = 0;
        }
        if self.kind == VehicleKind::Balloon {
            let (now, target) = (self.altitude(terrain), self.float_target(terrain, hover));
            self.float = Some(climb(now, target));
        }
        None
    }

    /// Out of health: a boat on the water sinks, one on land explodes; a balloon rises. Who is aboard is put out.
    fn destroyed(&mut self, terrain: &Heightmap) -> VehicleEvent {
        self.route.clear();
        match self.kind {
            VehicleKind::Boat if is_sea(terrain, self.cell()) => {
                self.state = State::Sinking {
                    depth: 0,
                    pitch: Angle::ZERO,
                }
            }
            VehicleKind::Boat => return VehicleEvent::Exploded,
            VehicleKind::Balloon => self.state = State::Rising { climbed: 0 },
        }
        VehicleEvent::PutOut
    }

    /// One step of the way to `to`, planned again when the ground changed; parked once there, or when no way leads
    /// there.
    fn travel(&mut self, to: (u16, u16), speed: u16, ground: &impl Ground) {
        let mobility = self.kind.mobility();
        if !self.planned {
            match path::route(ground, mobility, (self.x, self.z), to, true) {
                Some(route) => self.route = route.into_iter().rev().collect(),
                None => {
                    self.state = State::Parked;
                    self.route.clear();
                    return;
                }
            }
            self.planned = true;
        }
        let Some(&next) = self.route.last() else {
            self.state = State::Parked;
            return;
        };
        let (dx, dz) = (torus_delta(self.x, next.0), torus_delta(self.z, next.1));
        if (dx, dz) != (0, 0) {
            self.heading = atan2(dz, dx);
        }
        let dist = isqrt((dx * dx + dz * dz) as u32) as i32;
        let speed = speed as i32;
        let (sx, sz) = if dist <= speed {
            (dx, dz)
        } else {
            (dx * speed / dist, dz * speed / dist)
        };
        let (nx, nz) = (
            self.x.wrapping_add(sx as u16),
            self.z.wrapping_add(sz as u16),
        );
        let cell = (
            (nx as u32 / WORLD_UNITS_PER_CELL) as i32,
            (nz as u32 / WORLD_UNITS_PER_CELL) as i32,
        );
        if cell != self.cell() && !ground.passable(mobility, cell) {
            self.planned = false;
            return;
        }
        (self.x, self.z) = (nx, nz);
        if (nx, nz) == next {
            self.route.pop();
            if self.route.is_empty() {
                self.state = State::Parked;
            }
        }
    }
}

/// Its speed next turn from `speed`: towards `cruise` while its driver moves, down to a stop while it is stopped
/// ("Driving: the driver is only a moving/stopped switch" [exe]). Stopped, the original parks at the next cell
/// centre and sets off again on the driver's next move; ours holds still where it is, still moving to its
/// destination, and speeds up again from there [ours].
pub fn next_speed(speed: u16, driving: bool, cruise: u16) -> u16 {
    match driving {
        true => (speed.max(ACCEL_FROM) as u32 * 56 / 32).min(cruise as u32) as u16,
        false if speed < DECEL_FLOOR => speed.min(1),
        false => (speed as u32 * 22 / 32) as u16,
    }
}

/// Where vehicle hut `b` puts its new vehicle, and its heading: out past its jetty side (local +z), facing away
/// from the hut. A boat on the open sea nearest that point within `LAUNCH_SEARCH` cells (None without); a balloon
/// just past that side.
pub fn launch_point(
    b: &crate::building::Building,
    kind: VehicleKind,
    terrain: &Heightmap,
) -> Option<((u16, u16), Angle)> {
    let f = b.kind.footprint();
    let out = b.local_point((
        f.offset.0,
        f.offset.1 + f.half.1 + WORLD_UNITS_PER_CELL as i32 / 2,
    ));
    let centre = b.centre();
    let heading = atan2(torus_delta(centre.1, out.1), torus_delta(centre.0, out.0));
    if kind == VehicleKind::Balloon {
        return Some((out, heading));
    }
    let (cx, cz) = (
        (out.0 as u32 / WORLD_UNITS_PER_CELL) as i32,
        (out.1 as u32 / WORLD_UNITS_PER_CELL) as i32,
    );
    let sea = (-LAUNCH_SEARCH..=LAUNCH_SEARCH)
        .flat_map(|dz| (-LAUNCH_SEARCH..=LAUNCH_SEARCH).map(move |dx| (cx + dx, cz + dz)))
        .filter(|&c| crate::unit::is_sea(terrain, c))
        .min_by_key(|&(x, z)| ((x - cx).pow(2) + (z - cz).pow(2), z, x))?;
    let size = terrain.size() as i32;
    Some((
        crate::slots::cell_centre((sea.0.rem_euclid(size), sea.1.rem_euclid(size))),
        heading,
    ))
}

/// Where an empty vehicle may rest [ours, after "Parking and the shore"]: a boat on a water cell next to land (by
/// the shore, where people board it), a balloon anywhere but over the water.
pub fn resting(kind: VehicleKind, terrain: &Heightmap, cell: (i32, i32)) -> bool {
    let water = is_sea(terrain, cell);
    match kind {
        VehicleKind::Boat => water && by_the_shore(terrain, cell),
        VehicleKind::Balloon => !water,
    }
}

/// Whether one of the 8 cells around `cell` can be walked on: a boat there is at the shore.
pub fn by_the_shore(terrain: &Heightmap, (x, z): (i32, i32)) -> bool {
    (-1..=1)
        .flat_map(|dz| (-1..=1).map(move |dx| (dx, dz)))
        .filter(|&d| d != (0, 0))
        .any(|(dx, dz)| Mobility::Walk.passable(terrain, (x + dx, z + dz)))
}

/// How high a balloon floats over `cell` (`Vehicle::float_target`): over a building's walls, a visible tree or a totem
/// standing there, higher than over bare ground.
pub fn hover_over(
    walls: &path::Walls,
    trees: &[crate::tree::Tree],
    totems: &[crate::totem::Totem],
    sites: &[crate::site::ReincarnationSite],
    cell: (i32, i32),
) -> u16 {
    let at = |x: u16, z: u16| {
        (
            (x as u32 / WORLD_UNITS_PER_CELL) as i32,
            (z as u32 / WORLD_UNITS_PER_CELL) as i32,
        )
    };
    let tall = walls.at(cell).is_some()
        || trees.iter().any(|t| t.is_visible() && t.cell() == cell)
        || totems.iter().any(|t| !t.is_gone() && at(t.x, t.z) == cell)
        || sites.iter().any(|s| s.enabled && at(s.x, s.z) == cell);
    if tall { HOVER_OVER_TALL } else { HOVER }
}

/// One turn of a balloon's height from `now` towards `target`: at most `CLIMB_RATE` up or `SINK_RATE` down, landing
/// exactly on it [exe].
pub fn climb(now: u16, target: u16) -> u16 {
    if target > now {
        now + (target - now).min(CLIMB_RATE)
    } else {
        now - (now - target).min(SINK_RATE)
    }
}

/// The ground's height at world point `p`, the sea at 0.
fn ground_at(terrain: &Heightmap, p: (u16, u16)) -> u16 {
    terrain
        .height_at(p.0 as u32, p.1 as u32, WORLD_UNITS_PER_CELL)
        .max(0) as u16
}

/// Whether `a` is within `reach` of `b` on both axes, the short way around the torus.
fn within(a: (u16, u16), b: (u16, u16), reach: u16) -> bool {
    torus_delta(a.0, b.0).unsigned_abs() <= reach as u32
        && torus_delta(a.1, b.1).unsigned_abs() <= reach as u32
}

/// `roll` one `KEEL_STEP` further over to `side`, at most `KEEL_MAX`.
fn keel(roll: Angle, side: Side) -> Angle {
    let max = KEEL_MAX.signed();
    Angle::ZERO.turned((roll.signed() + KEEL_STEP * side.sign()).clamp(-max, max))
}

impl GameMap {
    /// Adds `v` with a fresh id; its id.
    pub fn add_vehicle(&mut self, v: Vehicle) -> VehicleId {
        let id = self.new_id_of();
        self.vehicles.insert(id, v);
        id
    }

    pub fn vehicle(&self, id: VehicleId) -> Option<&Vehicle> {
        self.vehicles.get(id)
    }

    /// Every vehicle's turn, then what it did (`VehicleEvent`), then its passengers moved along with it. On
    /// `DRIFT_EVERY`, empty vehicles parked away from a resting place first drift to the nearest free one.
    pub(crate) fn tend_vehicles(&mut self) {
        self.sync_passengers();
        if DRIFT_EVERY.fires(self.now, 0) {
            self.drift_to_rest();
        }
        let (now, mut rng) = (self.now, self.rng);
        let ground = Walled {
            terrain: &self.terrain,
            walls: &self.walls,
            blockers: &self.blockers,
            inside: None,
            failed: None,
            regions: None,
        };
        let (trees, totems) = (&self.trees, &self.totems);
        let sites = &self.sites;
        let hover = |cell: (i32, i32)| hover_over(&self.walls, trees, totems, sites, cell);
        let events: Vec<(VehicleId, VehicleEvent)> = self
            .vehicles
            .iter_mut()
            .filter_map(|(id, v)| v.tick(now, &ground, hover, &mut rng).map(|e| (id, e)))
            .collect();
        self.rng = rng;
        for (id, event) in events {
            match event {
                VehicleEvent::PutOut => self.put_out(id),
                VehicleEvent::Sunk => self.vehicles.retain(|v, _| v != id),
                VehicleEvent::Exploded => {
                    self.put_out(id);
                    if let Some(v) = self.vehicles.get(id) {
                        let blast = crate::blast::effect(v.owner, (v.x, v.z));
                        self.add_effect(blast);
                    }
                    self.vehicles.retain(|v, _| v != id);
                }
            }
        }
        self.carry_passengers();
        self.tend_riders();
    }

    /// Unit `i` sent into the vehicle hut whose stored corner is `site`: a brave joins its crew (`work`) while it has
    /// room (`VehicleKind::crew`), anyone else walks to its door.
    pub(crate) fn join_crew(&mut self, i: usize, site: (u16, u16)) {
        let Some(b) = self.building_at_corner(site).map(|b| &self.buildings[b]) else {
            return;
        };
        let (id, door, kind) = (b.id, b.door(), b.kind);
        let cap = VehicleKind::made_by(kind).map_or(0, VehicleKind::crew);
        let room = self
            .workers(id)
            .filter(|u| u.id != self.units[i].id)
            .count()
            < cap as usize;
        if self.units[i].kind == UnitKind::Brave && room {
            self.units[i].start(Order::Stop);
            self.units[i].work = Some(id);
            self.units[i].gather = crate::work::Gather::New;
        } else {
            self.units[i].start(Order::MoveTo {
                x: door.0,
                z: door.1,
            });
        }
    }

    /// Each built vehicle hut with its vehicle's wood on the pile: the wood is spent and the vehicle comes out
    /// (`launch_point`) with the first idle one of the crew aboard; a computer tribe's hut then lets the others go. No
    /// room for a boat on the water: it waits.
    pub(crate) fn tend_vehicle_huts(&mut self) {
        for k in 0..self.buildings.len() {
            let b = &self.buildings[k];
            let Some(kind) =
                VehicleKind::made_by(b.kind).filter(|_| b.stage() == crate::building::Stage::Built)
            else {
                continue;
            };
            let id = b.id;
            let Some(driver) = self.workers(id).find(|u| u.idle_in_crew()).map(|u| u.id) else {
                self.buildings[k].crew_wait = 0;
                continue;
            };
            let b = &mut self.buildings[k];
            b.crew_wait = b.crew_wait.saturating_add(1);
            let cost = self.balance.wood.vehicle(kind);
            if b.stock < cost {
                continue;
            }
            let Some((at, heading)) = launch_point(&self.buildings[k], kind, &self.terrain) else {
                continue;
            };
            let b = &mut self.buildings[k];
            b.stock -= cost;
            let (owner, door) = (b.owner, b.door());
            let vehicle = self.add_vehicle(Vehicle::new(kind, owner, at, heading));
            if let Some(u) = self.unit_mut(driver) {
                u.work = None;
                u.start(Order::Stop);
                (u.inside, u.aboard, u.x, u.z) = (None, Some(vehicle), at.0, at.1);
            }
            self.vehicles.get_mut(vehicle).unwrap().seat(driver, owner);
            if owner.tribe().is_some_and(|t| self.tribes.is_computer(t)) {
                self.release_crew(id, door);
            }
        }
    }

    /// The crew of the vehicle hut `hut` is let go: those inside walk out by its `door`.
    pub(crate) fn release_crew(&mut self, hut: crate::building::BuildingId, door: (u16, u16)) {
        self.send_out(hut, door, |u| u.work == Some(hut));
        for u in self.units.iter_mut().filter(|u| u.work == Some(hut)) {
            u.work = None;
        }
    }

    /// The wood on building `i`'s pile towards its next vehicle and what one takes, if it is a built vehicle hut with
    /// some there: its progress.
    pub fn launch_progress(&self, i: usize) -> Option<(u8, u8)> {
        let b = self.buildings.get(i)?;
        let kind = VehicleKind::made_by(b.kind)
            .filter(|_| b.stage() == crate::building::Stage::Built && b.stock > 0)?;
        let cost = self.balance.wood.vehicle(kind);
        Some((b.stock.min(cost), cost))
    }

    /// Unit `i` takes `Order::Board`: anyone but wildmen walks to the ground nearest the vehicle (`AtVehicle` once
    /// there, `board`), if it may get on.
    pub(crate) fn go_board(&mut self, i: usize, vehicle: VehicleId) {
        let u = &self.units[i];
        let Some(v) = self.vehicle(vehicle).filter(|v| v.welcomes(u.owner)) else {
            return;
        };
        if u.kind == UnitKind::Wildman || u.aboard.is_some() {
            return;
        }
        let cell = path::nearest_reachable(&self.ground(), Mobility::Walk, u.cell(), v.cell());
        let stand = path::closest_point_in_cell(cell, (v.x, v.z));
        self.units[i].go_board(vehicle, stand);
    }

    /// Unit `i` is next to the vehicle `vehicle`: it gets on if within `BOARD_REACH` and still welcome, else stays
    /// where it is. A piece of wood it carries is put down where it stood.
    pub(crate) fn board(&mut self, i: usize, vehicle: VehicleId) {
        let u = &self.units[i];
        let Some(v) = self
            .vehicle(vehicle)
            .filter(|v| v.welcomes(u.owner) && within((u.x, u.z), (v.x, v.z), BOARD_REACH))
        else {
            return;
        };
        let (at, id, owner, apparent) = ((v.x, v.z), u.id, u.owner, u.apparent_owner());
        let u = &mut self.units[i];
        let from = (u.x, u.z);
        if u.carrying > 0 {
            u.carrying = 0;
            self.wood.push(crate::wood::WoodPiece::new(from.0, from.1));
        }
        let u = &mut self.units[i];
        u.start(Order::Stop);
        (u.inside, u.aboard, (u.x, u.z)) = (None, Some(vehicle), at);
        u.action = Action::Boarding {
            from,
            left: Countdown::new(BOARD_JUMP),
        };
        self.vehicles
            .get_mut(vehicle)
            .unwrap()
            .seat_as(id, owner, apparent);
    }

    /// Sends the vehicle `id` to `to`, or to the closest point it can reach (a boat to the shore nearest a point
    /// inland); another vehicle there or going there: to the nearest free cell (one vehicle a cell).
    pub fn move_vehicle(&mut self, id: VehicleId, to: (u16, u16)) {
        let Some(v) = self.vehicle(id) else { return };
        let goal = (
            (to.0 as u32 / WORLD_UNITS_PER_CELL) as i32,
            (to.1 as u32 / WORLD_UNITS_PER_CELL) as i32,
        );
        let ground = self.ground();
        let cell = path::nearest_reachable(&ground, v.kind.mobility(), v.cell(), goal);
        let taken = self.berths_taken(id);
        let free =
            path::nearest_matching(&ground, v.kind.mobility(), cell, |c| !taken.contains(&c))
                .unwrap_or(cell);
        let to = if free == cell {
            path::closest_point_in_cell(cell, to)
        } else {
            crate::slots::cell_centre(free)
        };
        let v = self.vehicles.get_mut(id).unwrap();
        v.go(to);
        v.chasing = None;
    }

    /// The vehicle `id`'s driver, a firewarrior attacking something at `goal`: out of reach, it drives there when the
    /// vehicle is parked or already chasing (a player's move goes first), again each time the goal moves a cell; in
    /// reach, the chase stops. `[ours]`: the original's passengers only wait (combat.md "Firebolts").
    pub(crate) fn chase(&mut self, id: VehicleId, goal: (u16, u16), in_reach: bool) {
        let Some(v) = self.vehicle(id) else { return };
        if in_reach || v.is_destroyed() {
            self.end_chase(id);
            return;
        }
        let far = |c: (u16, u16)| {
            crate::unit::torus_delta(c.0, goal.0).abs() >= WORLD_UNITS_PER_CELL as i32
                || crate::unit::torus_delta(c.1, goal.1).abs() >= WORLD_UNITS_PER_CELL as i32
        };
        let free = v.state == State::Parked || v.chasing.is_some();
        if free && v.chasing.is_none_or(far) {
            self.move_vehicle(id, goal);
            self.vehicles.get_mut(id).unwrap().chasing = Some(goal);
        }
    }

    /// The driver of the vehicle `id` panics in their seat (rev/angel-of-death.md "Angel of Death mechanics" [exe]): a
    /// parked one sets off for their last destination; a balloon already within `PANIC_ARRIVED` of it lets them off
    /// instead, if they can get off there.
    pub(crate) fn driver_panics(&mut self, id: VehicleId) {
        let Some(v) = self.vehicle(id).filter(|v| v.state == State::Parked) else {
            return;
        };
        let (Some(to), Some(&driver)) = (v.last_to, v.passengers.first()) else {
            return;
        };
        let near = |a: u16, b: u16| crate::unit::torus_delta(a, b).abs() <= PANIC_ARRIVED;
        let there = near(v.x, to.0) && near(v.z, to.1);
        match v.kind {
            VehicleKind::Balloon if there => self.get_off(id, &[driver]),
            _ if there => {}
            _ => self.move_vehicle(id, to),
        }
    }

    /// The vehicle `id` stops chasing, where it is.
    pub(crate) fn end_chase(&mut self, id: VehicleId) {
        if let Some(v) = self.vehicles.get_mut(id).filter(|v| v.chasing.is_some()) {
            v.stop();
            v.chasing = None;
        }
    }

    /// Whether `u` drives the vehicle it is aboard (its first passenger).
    pub fn drives(&self, u: &Unit) -> Option<VehicleId> {
        u.aboard.filter(|&v| {
            self.vehicle(v)
                .is_some_and(|v| v.passengers.first() == Some(&u.id))
        })
    }

    /// An order to unit `i`, aboard a vehicle: it stays aboard and the vehicle follows it (rev/vehicles.md "Vehicle
    /// passengers given an order", corrected [exe, live]): a move takes its vehicle there, a stop stops it, `GetOff`
    /// gets it off; an attack is fought from the vehicle by a firewarrior, else held (`Unit::riding_to`) while the
    /// vehicle takes it towards the target (`tend_riders`); it takes no other order before getting off.
    pub(crate) fn order_aboard(&mut self, i: usize, order: Order) {
        let Some(vehicle) = self.units[i].aboard else {
            return;
        };
        self.units[i].riding_to = None;
        match order {
            Order::MoveTo { x, z } => self.move_vehicle(vehicle, (x, z)),
            Order::Stop => {
                if let Some(v) = self.vehicles.get_mut(vehicle) {
                    v.stop();
                }
            }
            Order::GetOff => {
                let unit = self.units[i].id;
                self.get_off(vehicle, &[unit]);
            }
            Order::Attack { target } if self.units[i].kind.stats().throws => {
                self.go_attack(i, target)
            }
            Order::Attack { target } => {
                if let Some(at) = self.target_point(target) {
                    self.units[i].riding_to = Some(target);
                    self.move_vehicle(vehicle, at);
                }
            }
            _ => {}
        }
    }

    /// Each rider holding an attack (`Unit::riding_to`), every turn: a balloon puts it off once within `RIDER_OFF` of
    /// its target on both axes, a boat once stopped (parked by the shore: the riders of its route land there
    /// together); a vehicle stopped short is sent on; once down and free, the rider attacks. A target gone drops it.
    pub(crate) fn tend_riders(&mut self) {
        for i in 0..self.units.len() {
            let Some(target) = self.units[i].riding_to else {
                continue;
            };
            let Some(to) = self
                .target_point(target)
                .filter(|_| self.units[i].is_alive())
            else {
                self.units[i].riding_to = None;
                continue;
            };
            let Some(vehicle) = self.units[i].aboard else {
                if self.units[i].is_free() {
                    self.units[i].riding_to = None;
                    self.go_attack(i, target);
                }
                continue;
            };
            let Some(v) = self.vehicle(vehicle) else {
                self.units[i].riding_to = None;
                continue;
            };
            let near = within(to, (v.x, v.z), RIDER_OFF);
            let stopped = v.state == State::Parked;
            let off = match v.kind {
                VehicleKind::Balloon => near,
                VehicleKind::Boat => stopped,
            };
            if off && self.can_unload(vehicle) {
                let id = self.units[i].id;
                self.get_off(vehicle, &[id]);
            } else if stopped && !near {
                self.move_vehicle(vehicle, to);
            }
        }
    }

    /// Orders sending the player's `units` to `to`: those aboard move their vehicle there (one order per vehicle), or
    /// get off (each its `Order::GetOff`; the others aboard stay) when it is stopped and `to` is walkable ground right
    /// next to it (`gets_off_at`); the others walk there (`dispatch`), each to its own standing spot (marching there
    /// in formations of their own kind on the way, formation.rs).
    pub fn move_orders(&self, player: TribeId, units: &[UnitId], to: (u16, u16)) -> Vec<Command> {
        let mut vehicles: Vec<VehicleId> = Vec::new();
        let (mut walkers, mut getting_off) = (Vec::new(), Vec::new());
        for &id in units {
            match self
                .unit(id)
                .filter(|u| u.owner == player && u.is_alive())
                .map(|u| u.aboard)
            {
                Some(Some(v)) if self.gets_off_at(v, to) => getting_off.push(Command::OrderUnit {
                    player,
                    unit: id,
                    order: Order::GetOff,
                }),
                Some(Some(v)) if !vehicles.contains(&v) => vehicles.push(v),
                Some(Some(_)) => {}
                _ => walkers.push(id),
            }
        }
        let moves = vehicles.into_iter().map(|vehicle| Command::MoveVehicle {
            player,
            vehicle,
            to,
        });
        let dispatched = if walkers.is_empty() {
            Vec::new()
        } else {
            self.dispatch(player, &walkers, to)
        };
        getting_off
            .into_iter()
            .chain(moves)
            .chain(dispatched)
            .collect()
    }

    /// Whether a click at `to` gets the people aboard `id` off rather than moving it: it is stopped (parked: a boat by
    /// the shore), `to` is walkable ground within `UNLOAD_REACH` of it, and they can get off there (`can_unload`).
    pub fn gets_off_at(&self, id: VehicleId, to: (u16, u16)) -> bool {
        let Some(v) = self.vehicle(id) else {
            return false;
        };
        let cell = (
            (to.0 as u32 / WORLD_UNITS_PER_CELL) as i32,
            (to.1 as u32 / WORLD_UNITS_PER_CELL) as i32,
        );
        v.state == State::Parked
            && within(to, (v.x, v.z), UNLOAD_REACH)
            && self.ground().passable(Mobility::Walk, cell)
            && self.can_unload(id)
    }

    /// Where the people aboard `id` get off, in seat order: free spots on the walkable ground nearest the vehicle,
    /// within `UNLOAD_REACH`. Empty when there is none (a boat away from the shore): nobody can get off.
    pub fn unload_spots(&self, id: VehicleId) -> Vec<(u16, u16)> {
        let n = self.vehicle(id).map_or(0, |v| v.passengers.len());
        self.spots_off(id, n)
    }

    /// `n` free spots to get off `id` onto (see `unload_spots`).
    fn spots_off(&self, id: VehicleId, n: usize) -> Vec<(u16, u16)> {
        let Some(v) = self
            .vehicle(id)
            .filter(|v| !v.passengers.is_empty() && n > 0)
        else {
            return Vec::new();
        };
        let ground = self.ground();
        let reach = (UNLOAD_REACH as u32 / WORLD_UNITS_PER_CELL) as i32;
        let (cx, cz) = v.cell();
        let near = (-reach..=reach)
            .flat_map(|dz| (-reach..=reach).map(move |dx| (dx, dz)))
            .filter(|&(dx, dz)| ground.passable(Mobility::Walk, (cx + dx, cz + dz)))
            .min_by_key(|&(dx, dz)| (dx * dx + dz * dz, dz, dx));
        let Some((dx, dz)) = near else {
            return Vec::new();
        };
        let taken = self.taken_spots(&v.passengers);
        let from = crate::slots::spot_of(crate::slots::cell_centre((cx + dx, cz + dz)));
        crate::slots::free_spots_near(&ground, from, &taken, n)
            .into_iter()
            .map(crate::slots::spot_centre)
            .filter(|&p| within(p, (v.x, v.z), UNLOAD_REACH))
            .collect()
    }

    /// Whether anyone aboard `id` can get off now.
    pub fn can_unload(&self, id: VehicleId) -> bool {
        !self.unload_spots(id).is_empty()
    }

    /// `unit` hops from vehicle `from` onto `to` (rev/vehicles.md "The ferry trip" [exe]): `from` stops where it is;
    /// whether `to` took him.
    pub(crate) fn hop(&mut self, unit: UnitId, from: VehicleId, to: VehicleId) -> bool {
        let Some((owner, apparent)) = self.unit(unit).map(|u| (u.owner, u.apparent_owner())) else {
            return false;
        };
        let Some(at) = self
            .vehicle(to)
            .filter(|v| v.welcomes(owner))
            .map(|v| (v.x, v.z))
        else {
            return false;
        };
        if let Some(f) = self.vehicles.get_mut(from) {
            f.passengers.retain(|&p| p != unit);
            f.stop();
        }
        if let Some(u) = self.unit_mut(unit) {
            (u.aboard, (u.x, u.z), u.action) = (Some(to), at, Action::Idle);
        }
        self.vehicles
            .get_mut(to)
            .unwrap()
            .seat_as(unit, owner, apparent);
        true
    }

    /// Everyone aboard `id` gets off (`get_off`).
    pub fn unload(&mut self, id: VehicleId) {
        let all = self
            .vehicle(id)
            .map_or(Vec::new(), |v| v.passengers.clone());
        self.get_off(id, &all);
    }

    /// Those of `units` aboard `id` get off, each onto its own spot (`spots_off`), jumping down to it
    /// (`Action::Alighting`); those left without one stay aboard, as do the others.
    pub fn get_off(&mut self, id: VehicleId, units: &[UnitId]) {
        let leaving: Vec<UnitId> = self.vehicle(id).map_or(Vec::new(), |v| {
            v.passengers
                .iter()
                .copied()
                .filter(|p| units.contains(p))
                .collect()
        });
        let spots = self.spots_off(id, leaving.len());
        let Some(height) = self.vehicle(id).map(|v| v.altitude(&self.terrain)) else {
            return;
        };
        let Some(v) = self.vehicles.get_mut(id) else {
            return;
        };
        let from = (v.x, v.z);
        let off: Vec<UnitId> = leaving.into_iter().take(spots.len()).collect();
        v.passengers.retain(|p| !off.contains(p));
        for (unit, at) in off.into_iter().zip(spots) {
            if let Some(u) = self.unit_mut(unit) {
                u.aboard = None;
                (u.x, u.z) = at;
                u.action = Action::Alighting {
                    from,
                    height,
                    left: Countdown::new(BOARD_JUMP),
                };
            }
        }
    }

    /// The vehicle `id` loses `amount` health, unless it is of tribe `from`; at 0 it is destroyed on its next turn.
    /// Only an empty, still one stays hurt: moving or manned, it is whole again every turn.
    pub(crate) fn damage_vehicle(&mut self, id: VehicleId, amount: u16, from: Owner) {
        if let Some(v) = self.vehicles.get_mut(id).filter(|v| v.owner != from) {
            v.health.damage(amount);
        }
    }

    /// Empty parked vehicles away from a resting place (`resting`) drift to the nearest free one they reach.
    fn drift_to_rest(&mut self) {
        let adrift: Vec<VehicleId> = self
            .vehicles
            .iter()
            .filter(|(_, v)| {
                v.state == State::Parked
                    && v.passengers.is_empty()
                    && !resting(v.kind, &self.terrain, v.cell())
            })
            .map(|(id, _)| id)
            .collect();
        for id in adrift {
            let v = &self.vehicles.get(id).unwrap();
            let taken = self.berths_taken(id);
            let ground = self.ground();
            let berth = path::nearest_matching(&ground, v.kind.mobility(), v.cell(), |c| {
                resting(v.kind, &self.terrain, c) && !taken.contains(&c)
            });
            if let Some(cell) = berth {
                self.vehicles
                    .get_mut(id)
                    .unwrap()
                    .drift(crate::slots::cell_centre(cell));
            }
        }
    }

    /// The cells other vehicles than `except` stand in or are going to: one vehicle a cell.
    fn berths_taken(&self, except: VehicleId) -> Vec<(i32, i32)> {
        let cell = |p: (u16, u16)| {
            (
                (p.0 as u32 / WORLD_UNITS_PER_CELL) as i32,
                (p.1 as u32 / WORLD_UNITS_PER_CELL) as i32,
            )
        };
        self.vehicles
            .iter()
            .filter(|&(id, _)| id != except)
            .map(|(_, v)| match v.state {
                State::Moving { to } | State::Drifting { to } => cell(to),
                _ => v.cell(),
            })
            .collect()
    }

    /// Passengers no longer aboard (dead, gone, teleported off) leave their seat; units aboard a vehicle that does not
    /// hold them are aboard nothing.
    fn sync_passengers(&mut self) {
        let units = &self.units;
        let aboard = |id: VehicleId, p: UnitId| {
            units
                .binary_search_by_key(&p, |u| u.id)
                .ok()
                .is_some_and(|i| units[i].is_alive() && units[i].aboard == Some(id))
        };
        let throwing = |p: UnitId| {
            units
                .binary_search_by_key(&p, |u| u.id)
                .ok()
                .is_some_and(|i| matches!(units[i].action, crate::unit::Action::Throwing { .. }))
        };
        for (id, v) in self.vehicles.iter_mut() {
            v.passengers.retain(|&p| aboard(id, p));
            v.driver_stopped =
                v.kind == VehicleKind::Boat && v.passengers.first().is_some_and(|&p| throwing(p));
        }
        let vehicles = &self.vehicles;
        for u in self.units.iter_mut().filter(|u| u.aboard.is_some()) {
            let seated = u
                .aboard
                .and_then(|id| vehicles.get(id))
                .is_some_and(|v| v.passengers.contains(&u.id));
            if !seated {
                u.aboard = None;
            }
        }
    }

    /// Everyone aboard `id` gets out where it is: falling from a balloon, in the water off a boat at sea (where they
    /// drown, `Unit::tick`).
    pub(crate) fn put_out(&mut self, id: VehicleId) {
        let Some(v) = self.vehicles.get_mut(id) else {
            return;
        };
        let out = std::mem::take(&mut v.passengers);
        let (at, altitude, ground) = (
            (v.x, v.z),
            v.altitude(&self.terrain) as i32,
            self.terrain
                .height_at(v.x as u32, v.z as u32, WORLD_UNITS_PER_CELL),
        );
        for unit in out {
            if let Some(u) = self.unit_mut(unit) {
                u.aboard = None;
                (u.x, u.z) = at;
                if altitude > ground {
                    u.motion = Motion::flying(Velocity::ZERO, altitude);
                }
            }
        }
    }

    /// Passengers in `units` get out where `id` is, same consequence as `put_out` (falling/drowning if
    /// there's nothing beneath) — unlike `put_out`, everyone else aboard stays seated.
    pub(crate) fn evict(&mut self, id: VehicleId, units: &[UnitId]) {
        let Some(v) = self.vehicles.get_mut(id) else {
            return;
        };
        v.passengers.retain(|p| !units.contains(p));
        let (at, altitude, ground) = (
            (v.x, v.z),
            v.altitude(&self.terrain) as i32,
            self.terrain
                .height_at(v.x as u32, v.z as u32, WORLD_UNITS_PER_CELL),
        );
        for &unit in units {
            if let Some(u) = self.unit_mut(unit) {
                u.aboard = None;
                (u.x, u.z) = at;
                if altitude > ground {
                    u.motion = Motion::flying(Velocity::ZERO, altitude);
                }
            }
        }
    }

    /// `GIVE_UP_AND_SULK`'s sweep (`0x41CA10`): every non-shaman follower of `tribe`'s own vehicles is
    /// forced off (ai-scripts.md "Other ON/OFF switches", confirmed) — a shaman aboard stays seated.
    pub(crate) fn ai_force_off_vehicles(&mut self, tribe: TribeId) {
        let ids: Vec<VehicleId> = self
            .vehicles
            .iter()
            .filter(|(_, v)| v.commander() == Owner::Tribe(tribe))
            .map(|(id, _)| id)
            .collect();
        for id in ids {
            let non_shaman: Vec<UnitId> = self.vehicles.get(id).map_or(Vec::new(), |v| {
                v.passengers
                    .iter()
                    .copied()
                    .filter(|&p| self.unit(p).is_some_and(|u| u.kind != UnitKind::Shaman))
                    .collect()
            });
            if !non_shaman.is_empty() {
                self.evict(id, &non_shaman);
            }
        }
    }

    /// Passengers stand where their vehicle is.
    fn carry_passengers(&mut self) {
        for (_, v) in self.vehicles.iter() {
            for &p in &v.passengers {
                if let Ok(i) = self.units.binary_search_by_key(&p, |u| u.id) {
                    (self.units[i].x, self.units[i].z) = (v.x, v.z);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const C: i32 = 64;

    /// Land west of x = `C`, open sea from cell `C` east, with an island at (`C` + 20, `C`): its height points one in
    /// from the cells' edges, as a sea point needs its 8 neighbours at sea level too.
    fn coast() -> GameMap {
        let mut t = Heightmap::new(128);
        for z in 0..128 {
            for x in 0..C - 1 {
                t.set(x, z, 100);
            }
        }
        for z in C - 2..=C + 2 {
            for x in C + 19..=C + 21 {
                t.set(x, z, 100);
            }
        }
        GameMap::bare("coast", t, Vec::new())
    }

    fn at(cell: (i32, i32)) -> (u16, u16) {
        crate::slots::cell_centre(cell)
    }

    fn boat(map: &mut GameMap, cell: (i32, i32)) -> VehicleId {
        map.add_vehicle(Vehicle::new(
            VehicleKind::Boat,
            TribeId::Blue,
            at(cell),
            Angle::ZERO,
        ))
    }

    fn aboard(map: &mut GameMap, v: VehicleId, n: usize) -> Vec<UnitId> {
        let at = {
            let v = map.vehicle(v).unwrap();
            (v.x, v.z)
        };
        (0..n)
            .map(|_| {
                let u = map.spawn(TribeId::Blue, UnitKind::Brave, at);
                u.aboard = Some(v);
                let id = u.id;
                map.vehicles.get_mut(v).unwrap().seat(id, TribeId::Blue);
                id
            })
            .collect()
    }

    fn run(map: &mut GameMap, ticks: u32) {
        map.run(Ticks::new(ticks));
    }

    #[test]
    fn give_up_and_sulk_forces_off_non_shaman_followers_leaving_the_shaman_aboard() {
        let mut map = coast();
        let v = boat(&mut map, (C - 10, C)); // on dry land: no falling/drowning to muddy the assertion
        let on = {
            let veh = map.vehicle(v).unwrap();
            (veh.x, veh.z)
        };
        let shaman = map.spawn(TribeId::Blue, UnitKind::Shaman, on);
        shaman.aboard = Some(v);
        let shaman_id = shaman.id;
        map.vehicles
            .get_mut(v)
            .unwrap()
            .seat(shaman_id, TribeId::Blue);
        let brave = map.spawn(TribeId::Blue, UnitKind::Brave, on);
        brave.aboard = Some(v);
        let brave_id = brave.id;
        map.vehicles
            .get_mut(v)
            .unwrap()
            .seat(brave_id, TribeId::Blue);
        map.ai_force_off_vehicles(TribeId::Blue);
        assert_eq!(
            map.unit(shaman_id).unwrap().aboard,
            Some(v),
            "the shaman stays seated"
        );
        assert_eq!(map.unit(brave_id).unwrap().aboard, None, "forced off");
        let passengers = &map.vehicle(v).unwrap().passengers;
        assert!(passengers.contains(&shaman_id) && !passengers.contains(&brave_id));
    }

    #[test]
    fn an_empty_still_vehicle_falls_apart_after_its_life_a_manned_one_never() {
        let mut map = coast();
        let empty = boat(&mut map, (C, C));
        let manned = boat(&mut map, (C + 8, C));
        aboard(&mut map, manned, 1);
        run(&mut map, LIFE as u32 - 1);
        assert_eq!(map.vehicle(empty).unwrap().health.current(), 1);
        assert_eq!(
            map.vehicle(manned).unwrap().health.current(),
            LIFE,
            "refilled every turn"
        );
        run(&mut map, 1);
        assert!(
            matches!(map.vehicle(empty).unwrap().state, State::Sinking { .. }),
            "on the coast's water it sinks"
        );
        run(&mut map, (SUNK_DEPTH / SINK_STEP) as u32);
        assert!(map.vehicle(empty).is_none(), "gone under");
        assert!(map.vehicle(manned).is_some());
    }

    #[test]
    fn a_panicked_driver_sets_off_a_stopped_boat_and_gets_off_a_balloon_that_has_arrived() {
        let mut map = coast();
        let v = boat(&mut map, (C + 5, C));
        aboard(&mut map, v, 2);
        run(&mut map, BOARD_WAIT.get());
        map.driver_panics(v);
        assert_eq!(
            map.vehicle(v).unwrap().state,
            State::Parked,
            "nowhere to go"
        );
        map.move_vehicle(v, at((C + 14, C + 6)));
        run(&mut map, 10);
        map.vehicles.get_mut(v).unwrap().stop();
        map.driver_panics(v);
        assert!(matches!(
            map.vehicle(v).unwrap().state,
            State::Moving { .. }
        ));
        assert_eq!(map.vehicle(v).unwrap().passengers.len(), 2, "both seated");

        let v = map.add_vehicle(Vehicle::new(
            VehicleKind::Balloon,
            TribeId::Blue,
            at((C - 10, C)),
            Angle::ZERO,
        ));
        let people = aboard(&mut map, v, 2);
        map.driver_panics(v);
        assert_eq!(map.vehicle(v).unwrap().passengers, people[1..]);
    }

    #[test]
    fn a_sinking_boat_goes_down_bow_up() {
        let mut map = coast();
        let v = boat(&mut map, (C + 5, C));
        map.vehicles.get_mut(v).unwrap().health = Health::new(1, LIFE);
        run(&mut map, 1 + 20);
        let State::Sinking { depth, pitch } = map.vehicle(v).unwrap().state else {
            panic!("sinking")
        };
        assert_eq!(
            (depth, pitch),
            (20 * SINK_STEP, Angle::new(20 * SINK_TILT as u32))
        );
    }

    #[test]
    fn shift_click_on_a_vehicle_by_the_shore_lets_its_lowest_id_passenger_off() {
        let mut map = coast();
        let v = boat(&mut map, (C, C));
        let people = aboard(&mut map, v, 3);
        map.apply(&crate::command::Command::GetOffOne {
            player: TribeId::Red,
            vehicle: v,
        });
        assert_eq!(
            map.vehicle(v).unwrap().passengers.len(),
            3,
            "not red's boat"
        );
        map.apply(&crate::command::Command::GetOffOne {
            player: TribeId::Blue,
            vehicle: v,
        });
        let first = *people.iter().min().unwrap();
        assert!(!map.vehicle(v).unwrap().passengers.contains(&first));
        assert_eq!(map.vehicle(v).unwrap().passengers.len(), 2, "one only");
        assert!(matches!(
            map.unit(first).unwrap().action,
            Action::Alighting { .. }
        ));
    }

    #[test]
    fn its_people_are_put_out_when_it_sinks_and_drown() {
        let mut map = coast();
        let v = boat(&mut map, (C + 5, C));
        let people = aboard(&mut map, v, 2);
        map.vehicles.get_mut(v).unwrap().health = Health::new(1, LIFE);
        run(&mut map, 1);
        assert!(
            matches!(map.vehicle(v).unwrap().state, State::Sinking { .. }),
            "manned, but out of health"
        );
        assert!(map.vehicle(v).unwrap().passengers.is_empty());
        run(&mut map, 1);
        assert!(people.iter().all(|&p| map.unit(p).unwrap().aboard.is_none()
            && matches!(map.unit(p).unwrap().action, Action::Drowning { .. })));
    }

    #[test]
    fn a_boat_destroyed_on_land_explodes() {
        let mut map = coast();
        let v = boat(&mut map, (C - 3, C));
        map.vehicles.get_mut(v).unwrap().health = Health::new(1, LIFE);
        run(&mut map, 1);
        assert!(map.vehicle(v).is_none());
        assert_eq!(map.effects.len(), 1, "a blast where it stood");
    }

    #[test]
    fn a_destroyed_balloon_rises_drops_its_people_and_bursts() {
        let mut map = coast();
        let v = map.add_vehicle(Vehicle::new(
            VehicleKind::Balloon,
            TribeId::Blue,
            at((C - 10, C)),
            Angle::ZERO,
        ));
        let people = aboard(&mut map, v, 2);
        map.vehicles.get_mut(v).unwrap().health = Health::new(1, LIFE);
        run(&mut map, 1);
        assert!(
            people
                .iter()
                .all(|&p| map.unit(p).unwrap().motion.airborne()),
            "they fall"
        );
        assert!(matches!(
            map.vehicle(v).unwrap().state,
            State::Rising { .. }
        ));
        let turns = (BURST_ALTITUDE - 100 - HOVER).div_ceil(RISE_STEP) as u32;
        run(&mut map, turns - 1);
        assert!(map.vehicle(v).is_some());
        run(&mut map, 1);
        assert!(map.vehicle(v).is_none(), "burst at {BURST_ALTITUDE}");
        assert_eq!(map.effects.len(), 1);
    }

    #[test]
    fn a_boat_on_raised_land_is_emptied_keels_over_and_rights_when_the_water_comes_back() {
        let mut map = coast();
        let v = boat(&mut map, (C + 5, C));
        let people = aboard(&mut map, v, 2);
        for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            map.terrain.set(C + 5 + dx, C + dz, 50);
        }
        run(&mut map, STRAND_EVERY.period());
        let state = map.vehicle(v).unwrap().state;
        assert!(matches!(state, State::Stranded { .. }), "{state:?}");
        assert!(map.vehicle(v).unwrap().passengers.is_empty());
        assert!(
            people
                .iter()
                .all(|&p| map.unit(p).unwrap().aboard.is_none())
        );
        assert!(
            (STRANDED_LIFE..STRANDED_LIFE + STRANDED_SPREAD as u16)
                .contains(&map.vehicle(v).unwrap().health.current())
        );
        run(&mut map, 100);
        let State::Stranded { roll, .. } = map.vehicle(v).unwrap().state else {
            panic!("stranded")
        };
        assert_eq!(roll.signed().abs(), KEEL_MAX.signed(), "on its side");
        for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            map.terrain.set(C + 5 + dx, C + dz, 0);
        }
        run(&mut map, 1);
        assert_eq!(map.vehicle(v).unwrap().state, State::Parked);
    }

    #[test]
    fn a_stranded_boat_explodes_once_its_short_life_is_out() {
        let mut map = coast();
        let v = boat(&mut map, (C + 5, C));
        for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            map.terrain.set(C + 5 + dx, C + dz, 50);
        }
        let gone = (0..STRAND_EVERY.period() + STRANDED_LIFE as u32 + STRANDED_SPREAD).find(|_| {
            map.tick();
            map.vehicle(v).is_none()
        });
        assert!(gone.is_some_and(|t| t + 1 >= STRAND_EVERY.period() + STRANDED_LIFE as u32));
        assert_eq!(map.effects.len(), 1, "it blew up");
    }

    #[test]
    fn a_boat_sails_round_the_island_to_the_far_coast_carrying_its_people() {
        let mut map = coast();
        let v = boat(&mut map, (C + 10, C));
        let people = aboard(&mut map, v, 2);
        let to = at((C + 23, C));
        map.vehicles.get_mut(v).unwrap().go(to);
        (0..400)
            .find(|_| {
                map.tick();
                map.vehicle(v).unwrap().state == State::Parked
            })
            .expect("arrived");
        let b = map.vehicle(v).unwrap();
        assert_eq!((b.x, b.z), to);
        assert!(
            is_sea(&map.terrain, b.cell()) && by_the_shore(&map.terrain, b.cell()),
            "on the water by the island"
        );
        assert!(people.iter().all(|&p| {
            map.unit(p)
                .is_some_and(|u| (u.x, u.z) == to && u.action == Action::Idle)
        }));
    }

    #[test]
    fn it_speeds_up_to_its_cruise_and_slows_to_a_stop_when_its_driver_stops() {
        let up: Vec<u16> = std::iter::successors(Some(0), |&s| Some(next_speed(s, true, CRUISE)))
            .take(7)
            .collect();
        assert_eq!(up, [0, 17, 29, 50, 87, 110, 110]);
        let down: Vec<u16> =
            std::iter::successors(Some(CRUISE), |&s| Some(next_speed(s, false, CRUISE)))
                .take(9)
                .collect();
        assert_eq!(down, [110, 75, 51, 35, 24, 16, 11, 7, 4]);
        assert_eq!(
            (
                next_speed(4, false, CRUISE),
                next_speed(1, false, CRUISE),
                next_speed(0, false, CRUISE)
            ),
            (1, 1, 0)
        );
    }

    /// Sends `v` far along the coast and runs it to its cruise speed, `driver` throwing fire from the turn it is up to speed.
    fn throws_aboard(map: &mut GameMap, v: VehicleId, driver: UnitId, turns: u32) -> Vec<u16> {
        map.vehicles.get_mut(v).unwrap().go(at((C + 10, C + 40)));
        let target = map.spawn(TribeId::Red, UnitKind::Brave, at((C - 20, C))).id;
        (0..BOARD_WAIT.get() + 6).for_each(|_| {
            map.tick();
        });
        assert_eq!(map.vehicle(v).unwrap().speed, CRUISE);
        (0..turns)
            .map(|_| {
                let i = map.units.binary_search_by_key(&driver, |u| u.id).unwrap();
                map.units[i].action = Action::Throwing {
                    target: crate::unit::Target::Unit(target),
                    left: Countdown::new(Ticks::new(100)),
                };
                map.tick();
                map.vehicle(v).unwrap().speed
            })
            .collect()
    }

    #[test]
    fn a_boat_whose_driver_throws_slows_to_a_stop_a_passenger_throwing_never_slows_it() {
        let mut map = coast();
        let v = boat(&mut map, (C + 10, C + 10));
        let people = aboard(&mut map, v, 2);
        assert_eq!(
            throws_aboard(&mut map, v, people[1], 10),
            [CRUISE; 10],
            "a passenger's throw changes nothing"
        );
        let mut map = coast();
        let v = boat(&mut map, (C + 10, C + 10));
        let people = aboard(&mut map, v, 2);
        let speeds = throws_aboard(&mut map, v, people[0], 12);
        assert_eq!(speeds[..3], [75, 51, 35]);
        let (x, z) = {
            let b = map.vehicle(v).unwrap();
            (b.x, b.z)
        };
        map.tick();
        assert_eq!(
            {
                let b = map.vehicle(v).unwrap();
                (b.x, b.z)
            },
            (x, z),
            "stopped once at 1"
        );
    }

    #[test]
    fn a_balloon_whose_driver_throws_keeps_its_speed() {
        let mut map = coast();
        let v = map.add_vehicle(Vehicle::new(
            VehicleKind::Balloon,
            TribeId::Blue,
            at((C + 10, C + 10)),
            Angle::ZERO,
        ));
        let people = aboard(&mut map, v, 1);
        assert_eq!(throws_aboard(&mut map, v, people[0], 10), [CRUISE; 10]);
    }

    #[test]
    fn it_waits_after_a_boarding_and_heads_where_it_goes() {
        let mut map = coast();
        let v = boat(&mut map, (C + 5, C + 10));
        aboard(&mut map, v, 1);
        map.vehicles.get_mut(v).unwrap().go(at((C + 5, C + 30)));
        let start = at((C + 5, C + 10));
        let pos = |m: &GameMap| m.vehicle(v).map(|v| (v.x, v.z)).unwrap();
        run(&mut map, BOARD_WAIT.get() - 1);
        assert_eq!(pos(&map), start, "still waiting");
        run(&mut map, 2);
        assert_ne!(pos(&map), start);
        assert_eq!(
            map.vehicle(v).unwrap().heading,
            Angle::new(512),
            "towards +z"
        );
    }

    #[test]
    fn a_boat_cannot_be_sent_inland() {
        let mut map = coast();
        let v = boat(&mut map, (C + 5, C));
        map.vehicles.get_mut(v).unwrap().go(at((C - 20, C)));
        run(&mut map, 1);
        assert_eq!(map.vehicle(v).unwrap().state, State::Parked);
    }

    fn braves(map: &mut GameMap, owner: TribeId, n: i32) -> Vec<UnitId> {
        (0..n)
            .map(|k| map.spawn(owner, UnitKind::Brave, at((C - 4, C - 3 + k))).id)
            .collect()
    }

    fn order(map: &mut GameMap, player: TribeId, units: &[UnitId], order: crate::unit::Order) {
        for &unit in units {
            map.apply(&Command::OrderUnit {
                player,
                unit,
                order,
            });
        }
    }

    fn until(map: &mut GameMap, ticks: u32, done: impl Fn(&GameMap) -> bool) -> bool {
        (0..ticks).any(|_| {
            map.tick();
            done(map)
        })
    }

    #[test]
    fn people_board_up_to_its_seats_the_others_stay_ashore() {
        let mut map = coast();
        let v = boat(&mut map, (C, C));
        let people = braves(&mut map, TribeId::Blue, 6);
        order(
            &mut map,
            TribeId::Blue,
            &people,
            Order::Board { vehicle: v },
        );
        let all_still = |m: &GameMap| {
            people
                .iter()
                .all(|&p| m.unit(p).unwrap().action == Action::Idle)
        };
        assert!(until(&mut map, 300, all_still));
        let b = map.vehicle(v).unwrap();
        assert_eq!(b.passengers.len(), 5, "a hard limit");
        let seated: Vec<UnitId> = people
            .iter()
            .copied()
            .filter(|&p| map.unit(p).unwrap().aboard == Some(v))
            .collect();
        assert_eq!(seated.len(), 5, "in the order they came");
        assert!(seated.iter().all(|&p| b.passengers.contains(&p)
            && (map.unit(p).unwrap().x, map.unit(p).unwrap().z) == (b.x, b.z)));
        assert_eq!(
            map.headcount(TribeId::Blue)
                .get(crate::headcount::State::InBoat, UnitKind::Brave),
            5
        );
    }

    #[test]
    fn a_disguised_spy_s_boat_passes_as_his_disguise_s_but_obeys_his_tribe() {
        let mut map = coast();
        let v = boat(&mut map, (C, C));
        let mine = braves(&mut map, TribeId::Blue, 2);
        let spy = mine[0];
        let u = map.unit_mut(spy).unwrap();
        u.kind = UnitKind::Spy;
        u.disguise_as(TribeId::Red, Ticks::new(10));
        order(&mut map, TribeId::Blue, &[spy], Order::Board { vehicle: v });
        let aboard = |m: &GameMap, id| m.unit(id).unwrap().aboard.is_some();
        assert!(until(&mut map, 300, |m| aboard(m, spy)));
        let b = map.vehicle(v).unwrap();
        assert_eq!(b.owner, Owner::Tribe(TribeId::Red), "what everyone sees");
        assert_eq!(b.commander(), Owner::Tribe(TribeId::Blue));
        assert!(!b.welcomes(TribeId::Red) && b.welcomes(TribeId::Blue));
        let moving = |m: &GameMap| matches!(m.vehicle(v).unwrap().state, State::Moving { .. });
        for (player, goes) in [(TribeId::Red, false), (TribeId::Blue, true)] {
            map.apply(&Command::MoveVehicle {
                player,
                vehicle: v,
                to: at((C + 4, C)),
            });
            assert_eq!(moving(&map), goes, "{player:?}");
        }
    }

    #[test]
    fn an_empty_enemy_boat_becomes_the_boarders_a_manned_one_takes_nobody_else() {
        let mut map = coast();
        let v = boat(&mut map, (C, C));
        map.vehicles.get_mut(v).unwrap().owner = Owner::Tribe(TribeId::Red);
        let mine = braves(&mut map, TribeId::Blue, 1);
        order(&mut map, TribeId::Blue, &mine, Order::Board { vehicle: v });
        assert!(until(&mut map, 300, |m| m
            .unit(mine[0])
            .unwrap()
            .aboard
            .is_some()));
        assert!(
            matches!(map.unit(mine[0]).unwrap().action, Action::Boarding { .. }),
            "jumping in"
        );
        assert_eq!(map.vehicle(v).unwrap().owner, Owner::Tribe(TribeId::Blue));
        let theirs = braves(&mut map, TribeId::Red, 1);
        order(&mut map, TribeId::Red, &theirs, Order::Board { vehicle: v });
        until(&mut map, 300, |_| false);
        assert_eq!(map.unit(theirs[0]).unwrap().aboard, None);
        assert_eq!(map.vehicle(v).unwrap().passengers, mine);
    }

    #[test]
    fn a_boat_takes_its_people_to_the_island_and_they_get_off_there() {
        let mut map = coast();
        let v = boat(&mut map, (C + 10, C));
        let people = aboard(&mut map, v, 3);
        assert!(!map.can_unload(v), "no shore within reach");
        let island = at((C + 20, C));
        for c in map.move_orders(TribeId::Blue, &people, island) {
            map.apply(&c);
        }
        assert!(until(&mut map, 600, |m| m.vehicle(v).unwrap().state
            == State::Parked));
        assert!(map.can_unload(v));
        map.apply(&Command::Unload {
            player: TribeId::Blue,
            vehicle: v,
        });
        assert!(map.vehicle(v).unwrap().passengers.is_empty());
        let b = map.vehicle(v).unwrap();
        for &p in &people {
            let u = map.unit(p).unwrap();
            assert_eq!(u.aboard, None);
            assert!(
                map.ground().passable(Mobility::Walk, u.cell()),
                "on the island"
            );
            assert!(within((u.x, u.z), (b.x, b.z), UNLOAD_REACH));
        }
        assert!(
            people
                .iter()
                .all(|&p| matches!(map.unit(p).unwrap().action, Action::Alighting { .. })),
            "jumping down"
        );
        run(&mut map, BOARD_JUMP.get());
        assert!(
            people
                .iter()
                .all(|&p| map.unit(p).unwrap().action == Action::Idle),
            "standing, not drowning"
        );
    }

    #[test]
    fn a_move_order_to_a_passenger_moves_its_vehicle_other_orders_wait_till_ashore() {
        let mut map = coast();
        let v = boat(&mut map, (C + 10, C));
        let people = aboard(&mut map, v, 1);
        map.apply(&Command::OrderUnit {
            player: TribeId::Blue,
            unit: people[0],
            order: Order::MoveTo {
                x: at((C + 10, C + 20)).0,
                z: at((C + 10, C + 20)).1,
            },
        });
        assert!(matches!(
            map.vehicle(v).unwrap().state,
            State::Moving { .. }
        ));
        map.apply(&Command::OrderUnit {
            player: TribeId::Blue,
            unit: people[0],
            order: Order::FetchWood,
        });
        assert_eq!(map.unit(people[0]).unwrap().aboard, Some(v));
        map.apply(&Command::MoveVehicle {
            player: TribeId::Red,
            vehicle: v,
            to: at((C + 30, C)),
        });
        assert_eq!(
            map.vehicle(v).unwrap().state,
            State::Moving {
                to: at((C + 10, C + 20))
            },
            "not theirs"
        );
    }

    #[test]
    fn people_in_a_balloon_sit_over_its_height_out_of_a_blasts_reach() {
        let mut map = coast();
        let v = map.add_vehicle(Vehicle::new(
            VehicleKind::Balloon,
            TribeId::Blue,
            at((C - 10, C)),
            Angle::ZERO,
        ));
        let people = aboard(&mut map, v, 2);
        let u = map.unit(people[0]).unwrap();
        assert_eq!(
            map.altitude(u),
            100 + HOVER + 60,
            "its height and its seat's"
        );
        map.add_effect(crate::blast::effect(TribeId::Red, at((C - 10, C))));
        run(&mut map, 3);
        assert!(
            people.iter().all(|&p| map.unit(p).unwrap().health.is_full()
                && map.unit(p).unwrap().aboard == Some(v))
        );
    }

    /// A built hut of `kind` on the coast, its jetty side to the sea (+x), with `wood` pieces lying inland.
    fn shipyard(kind: BuildingKind, wood: u16) -> (GameMap, usize) {
        let mut map = coast();
        map.add_building(crate::building::Building::new(
            kind,
            TribeId::Blue,
            ((C - 2) * 512) as u16,
            (C * 512) as u16,
            2,
        ));
        for k in 0..wood {
            map.wood.push(crate::wood::WoodPiece::new(
                at((C - 7, C - 2)).0 + 90 * k,
                at((C - 7, C - 2)).1,
            ));
        }
        map.update_walls();
        (map, 0)
    }

    fn crew(map: &mut GameMap, hut: usize, n: i32) -> Vec<UnitId> {
        let people = braves(map, TribeId::Blue, n);
        for c in map.enter_orders(TribeId::Blue, &people, hut) {
            map.apply(&c);
        }
        people
    }

    #[test]
    fn a_crew_brings_the_wood_then_a_boat_comes_out_on_the_sea_with_one_of_them_aboard() {
        let (mut map, hut) = shipyard(BuildingKind::BoatHut, 6);
        let people = crew(&mut map, hut, 3);
        let id = map.buildings[hut].id;
        assert_eq!(map.workers(id).count(), 3);
        assert!(until(&mut map, 6000, |m| !m.vehicles.is_empty()), "a boat");
        let (_, boat) = map.vehicles.entries().next().unwrap();
        assert_eq!(
            (boat.kind, boat.owner),
            (VehicleKind::Boat, Owner::Tribe(TribeId::Blue))
        );
        assert!(
            crate::unit::is_sea(&map.terrain, boat.cell()),
            "on the open sea"
        );
        assert_eq!(boat.passengers.len(), 1);
        let driver = boat.passengers[0];
        assert!(people.contains(&driver));
        assert_eq!(map.unit(driver).unwrap().work, None, "out of the crew");
        assert_eq!(map.workers(id).count(), 2, "the others go on");
        assert_eq!(
            map.buildings[hut].stock + map.wood.len() as u8,
            2,
            "4 pieces spent"
        );
    }

    #[test]
    fn half_the_crew_at_most_is_gone_for_wood_and_a_lone_one_waits() {
        let gone = |crew| (0..9).find(|&busy| !sends_for_wood(crew, busy, 100));
        assert_eq!(
            [1, 2, 3, 4, 6].map(gone),
            [Some(1), Some(1), Some(2), Some(2), Some(3)]
        );
        assert!(!sends_for_wood(1, 0, LONE_WAIT - 1) && sends_for_wood(1, 0, LONE_WAIT));
        assert!(!sends_for_wood(4, 1, 0), "one a turn");

        let (mut map, hut) = shipyard(BuildingKind::BoatHut, 6);
        crew(&mut map, hut, 4);
        let id = map.buildings[hut].id;
        for _ in 0..400 {
            map.tick();
            let out = map
                .workers(id)
                .filter(|u| u.fetching().is_some() || u.carrying > 0)
                .count();
            assert!(out <= 2, "{out} gone");
        }
    }

    #[test]
    fn with_nothing_to_do_the_crew_mills_about_outside() {
        let (mut map, hut) = shipyard(BuildingKind::BoatHut, 0);
        let people = crew(&mut map, hut, 3);
        run(&mut map, 300);
        let id = map.buildings[hut].id;
        let mut spots = std::collections::BTreeSet::new();
        for _ in 0..300 {
            map.tick();
            assert_eq!(map.workers(id).count(), 3, "still its crew");
            let u = map.unit(people[0]).unwrap();
            if u.action == crate::unit::Action::Idle && u.inside.is_none() {
                spots.insert((u.x, u.z));
            }
        }
        assert!(spots.len() >= 2, "{spots:?}");
        assert!(spots.iter().all(|&s| !map.behind_walls(s)
            && crate::map::torus_dist2(s, map.buildings[hut].centre()) < 2048 * 2048));
    }

    #[test]
    fn with_the_wood_there_the_vehicle_waits_for_nothing_but_its_crew() {
        let (mut map, hut) = shipyard(BuildingKind::BoatHut, 0);
        map.buildings[hut].stock = 4;
        assert_eq!(map.launch_progress(hut), Some((4, 4)));
        run(&mut map, 50);
        assert!(map.vehicles.is_empty(), "nobody inside");
        crew(&mut map, hut, 1);
        let id = map.buildings[hut].id;
        assert!(until(&mut map, 300, |m| !m.vehicles.is_empty()));
        assert_eq!(map.workers(id).count(), 0, "he drives it");
        assert_eq!(map.launch_progress(hut), None);
    }

    #[test]
    fn a_computers_hut_lets_its_crew_go_after_each_vehicle() {
        for computer in [true, false] {
            let (mut map, hut) = shipyard(BuildingKind::BoatHut, 0);
            let scripts = [computer as u8; 4];
            map.tribes =
                crate::tribes::Tribes::from_owners([TribeId::Blue]).with_ai_scripts(scripts);
            crew(&mut map, hut, 3);
            let id = map.buildings[hut].id;
            assert!(until(&mut map, 300, |m| m
                .workers(id)
                .filter(|u| u.idle_in_crew())
                .count()
                == 3));
            map.buildings[hut].stock = 4;
            map.tick();
            assert!(!map.vehicles.is_empty());
            assert_eq!(map.workers(id).count(), if computer { 0 } else { 2 });
        }
    }

    #[test]
    fn an_airship_hut_makes_a_balloon_by_the_hut() {
        let (mut map, hut) = shipyard(BuildingKind::AirshipHut, 0);
        map.buildings[hut].stock = VehicleKind::Balloon.default_wood_cost();
        let people = crew(&mut map, hut, 1);
        assert!(until(&mut map, 300, |m| !m.vehicles.is_empty()));
        let (vid, balloon) = map
            .vehicles
            .entries()
            .next()
            .map(|(id, v)| (*id, v.clone()))
            .unwrap();
        assert_eq!(balloon.kind, VehicleKind::Balloon);
        assert_eq!(map.unit(people[0]).unwrap().aboard, Some(vid));
        assert_eq!(map.buildings[hut].stock, 0);
    }

    #[test]
    fn only_braves_crew_and_only_four() {
        let (mut map, hut) = shipyard(BuildingKind::BoatHut, 0);
        let people = crew(&mut map, hut, 5);
        let warrior = map
            .spawn(TribeId::Blue, UnitKind::Warrior, at((C - 6, C + 3)))
            .id;
        for c in map.enter_orders(TribeId::Blue, &[warrior], hut) {
            map.apply(&c);
        }
        let id = map.buildings[hut].id;
        assert_eq!(
            map.workers(id).map(|u| u.id).collect::<Vec<_>>(),
            people[..4]
        );
        assert_eq!(map.unit(warrior).unwrap().work, None);
    }

    #[test]
    fn a_blast_sinks_a_worn_empty_enemy_boat_a_manned_or_own_one_holds() {
        let mut map = coast();
        let (empty, manned, own) = (
            boat(&mut map, (C + 6, C)),
            boat(&mut map, (C + 6, C + 1)),
            boat(&mut map, (C + 7, C)),
        );
        aboard(&mut map, manned, 1);
        map.vehicles.get_mut(own).unwrap().owner = Owner::Tribe(TribeId::Red);
        for v in [empty, manned, own] {
            map.vehicles.get_mut(v).unwrap().health = Health::new(140, LIFE);
        }
        map.add_effect(crate::blast::effect(TribeId::Red, at((C + 6, C))));
        run(&mut map, 3);
        assert!(
            matches!(map.vehicle(empty).unwrap().state, State::Sinking { .. }),
            "3 × 50 wore it out"
        );
        assert_eq!(
            map.vehicle(manned).unwrap().state,
            State::Parked,
            "whole again every turn"
        );
        assert_eq!(
            map.vehicle(own).unwrap().health.current(),
            140 - 3,
            "its own tribe's blast: only time"
        );
    }

    #[test]
    fn a_shaman_in_a_balloon_is_carried_into_range_then_casts() {
        let mut map = coast();
        map.sites = vec![crate::site::ReincarnationSite::at_cell(
            TribeId::Blue,
            (C - 30, C),
            0,
        )];
        map.tribe_state
            .iter_mut()
            .for_each(|t| t.spells = crate::spell_book::SpellBook::sandbox());
        let v = map.add_vehicle(Vehicle::new(
            VehicleKind::Balloon,
            TribeId::Blue,
            at((C - 20, C)),
            Angle::ZERO,
        ));
        let shaman = map
            .spawn(TribeId::Blue, UnitKind::Shaman, at((C - 20, C)))
            .id;
        map.unit_mut(shaman).unwrap().aboard = Some(v);
        map.vehicles.get_mut(v).unwrap().seat(shaman, TribeId::Blue);
        run(&mut map, BOARD_WAIT.get());
        let target = at((C + 20, C + 2));
        map.apply(&Command::Cast {
            player: TribeId::Blue,
            spell: crate::spell::Spell::Blast { at: target },
            on: None,
        });
        assert!(
            until(&mut map, 600, |m| !m.effects.is_empty()),
            "her balloon takes her into range, then she casts"
        );
        let b = map.vehicle(v).unwrap();
        assert!(
            torus_delta(b.x, target.0).abs() > 1024,
            "from afar, not over the target"
        );
        assert_eq!(map.unit(shaman).unwrap().aboard, Some(v));
    }

    #[test]
    fn a_shaman_in_a_boat_out_of_range_inland_lands_and_walks_on_to_cast() {
        let mut map = coast();
        map.sites = vec![crate::site::ReincarnationSite::at_cell(
            TribeId::Blue,
            (C - 30, C),
            0,
        )];
        map.tribe_state
            .iter_mut()
            .for_each(|t| t.spells = crate::spell_book::SpellBook::sandbox());
        let b = boat(&mut map, (C + 8, C));
        let shaman = map
            .spawn(TribeId::Blue, UnitKind::Shaman, at((C + 8, C)))
            .id;
        map.unit_mut(shaman).unwrap().aboard = Some(b);
        map.vehicles.get_mut(b).unwrap().seat(shaman, TribeId::Blue);
        run(&mut map, BOARD_WAIT.get());
        map.apply(&Command::Cast {
            player: TribeId::Blue,
            spell: crate::spell::Spell::Blast {
                at: at((C - 30, C)),
            },
            on: None,
        });
        assert!(
            until(&mut map, 3000, |m| !m.effects.is_empty()),
            "carried to the shore, then on foot into range"
        );
        assert_eq!(map.unit(shaman).unwrap().aboard, None, "landed");
    }

    #[test]
    fn an_empty_boat_at_sea_drifts_to_the_nearest_free_coast_and_stays() {
        let mut map = coast();
        let v = boat(&mut map, (C + 4, C));
        let berth = boat(&mut map, (C, C));
        assert!(
            resting(VehicleKind::Boat, &map.terrain, (C, C))
                && !resting(VehicleKind::Boat, &map.terrain, (C + 4, C))
        );
        assert!(
            !resting(VehicleKind::Boat, &map.terrain, (C - 1, C)),
            "the coast is land for a boat"
        );
        run(&mut map, DRIFT_EVERY.period());
        let State::Drifting { to } = map.vehicle(v).unwrap().state else {
            panic!("drifting")
        };
        let cell = ((to.0 / 512) as i32, (to.1 / 512) as i32);
        assert!(
            resting(VehicleKind::Boat, &map.terrain, cell) && cell != (C, C),
            "a free water cell by the shore: {cell:?}"
        );
        assert_eq!(
            map.vehicle(berth).unwrap().state,
            State::Parked,
            "already resting"
        );
        assert!(until(&mut map, 600, |m| m.vehicle(v).unwrap().state
            == State::Parked));
        assert_eq!(map.vehicle(v).unwrap().cell(), cell);
        assert_eq!(
            map.vehicle(v).unwrap().health.current(),
            LIFE,
            "whole while it drifted"
        );
    }

    #[test]
    fn a_manned_boat_never_drifts_and_two_never_share_a_cell() {
        let mut map = coast();
        let (a, b) = (boat(&mut map, (C + 4, C)), boat(&mut map, (C + 6, C)));
        aboard(&mut map, a, 1);
        aboard(&mut map, b, 1);
        let to = at((C + 10, C + 10));
        map.move_vehicle(a, to);
        map.move_vehicle(b, to);
        assert!(until(&mut map, 300, |m| m.vehicle(a).unwrap().state
            == State::Parked
            && m.vehicle(b).unwrap().state == State::Parked));
        assert_eq!(map.vehicle(a).unwrap().cell(), (C + 10, C + 10));
        assert_ne!(map.vehicle(b).unwrap().cell(), (C + 10, C + 10));
        run(&mut map, DRIFT_EVERY.period());
        assert_eq!(
            map.vehicle(a).unwrap().state,
            State::Parked,
            "at sea but manned"
        );
    }

    #[test]
    fn no_land_bridge_from_a_vehicle() {
        let mut map = coast();
        map.tribe_state
            .iter_mut()
            .for_each(|t| t.spells = crate::spell_book::SpellBook::sandbox());
        let v = boat(&mut map, (C + 2, C));
        let shaman = map
            .spawn(TribeId::Blue, UnitKind::Shaman, at((C - 2, C)))
            .id;
        let bridge = crate::spell::Spell::LandBridge {
            from: (C - 2, C),
            to: (C - 10, C),
        };
        assert!(map.can_cast(TribeId::Blue, &bridge));
        map.unit_mut(shaman).unwrap().aboard = Some(v);
        map.vehicles.get_mut(v).unwrap().seat(shaman, TribeId::Blue);
        let blast = crate::spell::Spell::Blast { at: at((C + 3, C)) };
        assert!(!map.can_cast(TribeId::Blue, &blast), "taking her seat");
        run(&mut map, BOARD_WAIT.get());
        assert!(map.can_cast(TribeId::Blue, &blast));
        assert!(!map.can_cast(TribeId::Blue, &bridge), "aboard");
        map.shaman_omni = true;
        assert!(
            map.can_cast(TribeId::Blue, &bridge),
            "a god bridges from the view"
        );
    }

    #[test]
    fn a_balloon_climbs_before_a_hill_and_comes_down_after() {
        let mut map = coast();
        map.terrain.raise((C - 20, C), 2, 400);
        let v = map.add_vehicle(Vehicle::new(
            VehicleKind::Balloon,
            TribeId::Blue,
            at((C - 30, C)),
            Angle::ZERO,
        ));
        aboard(&mut map, v, 1);
        map.vehicles.get_mut(v).unwrap().go(at((C - 10, C)));
        let (mut highest, mut before_hill) = (0, 0);
        let parked = until(&mut map, 600, |m| {
            m.vehicle(v).unwrap().state == State::Parked
        });
        assert!(parked);
        map.vehicles.get_mut(v).unwrap().go(at((C - 30, C)));
        for _ in 0..600 {
            map.tick();
            let b = map.vehicle(v).unwrap();
            let ground = ground_at(&map.terrain, (b.x, b.z));
            let altitude = b.altitude(&map.terrain);
            assert!(altitude >= ground, "never into the ground");
            highest = highest.max(altitude);
            if b.cell().0 == C - 16 {
                before_hill = before_hill.max(altitude);
            }
            if b.state == State::Parked {
                break;
            }
        }
        let peak = map.terrain.get(C - 20, C);
        assert!(highest >= peak + HOVER / 2, "over the hill: {highest}");
        assert!(before_hill > 100 + HOVER, "climbing before it");
        run(&mut map, 40);
        assert_eq!(
            map.vehicle(v).unwrap().altitude(&map.terrain),
            100 + HOVER,
            "down again"
        );
    }

    #[test]
    fn a_balloon_floats_over_a_building_and_a_tree_without_bumping_into_them() {
        let mut map = coast();
        map.add_building(crate::building::Building::new(
            BuildingKind::Hut { size: 1 },
            TribeId::Blue,
            ((C - 20) * 512) as u16,
            (C * 512) as u16,
            0,
        ));
        map.trees.push(crate::tree::Tree::new(
            (C - 27, C),
            0,
            crate::tree::MAX_SIZE,
        ));
        map.update_walls();
        let v = map.add_vehicle(Vehicle::new(
            VehicleKind::Balloon,
            TribeId::Blue,
            at((C - 40, C)),
            Angle::ZERO,
        ));
        aboard(&mut map, v, 1);
        map.vehicles.get_mut(v).unwrap().go(at((C - 10, C)));
        let (mut over_hut, mut over_tree, mut highest_over_hut) = (false, false, 0);
        for _ in 0..600 {
            map.tick();
            let b = map.vehicle(v).unwrap();
            let (cell, altitude) = (b.cell(), b.altitude(&map.terrain));
            let ground = ground_at(&map.terrain, (b.x, b.z));
            if map.walls.at(cell).is_some() {
                assert!(
                    altitude > ground + HOVER,
                    "climbing over the hut at {altitude}"
                );
                highest_over_hut = highest_over_hut.max(altitude - ground);
                over_hut = true;
            }
            if cell == (C - 27, C) {
                assert!(
                    altitude > ground + HOVER,
                    "climbing over the tree at {altitude}: a linear climb lags a lone cell"
                );
                over_tree = true;
            }
            if b.state == State::Parked {
                break;
            }
        }
        assert!(over_hut && over_tree);
        assert_eq!(
            highest_over_hut, HOVER_OVER_TALL,
            "at its height over the hut once it got there"
        );
        run(&mut map, 40);
        assert_eq!(
            map.vehicle(v).unwrap().altitude(&map.terrain),
            100 + HOVER,
            "down again past them"
        );
    }

    #[test]
    fn a_balloon_climbs_22_and_sinks_16_a_turn_landing_on_its_height() {
        assert_eq!(climb(200, 1000), 222);
        assert_eq!(climb(990, 1000), 1000, "lands exactly");
        assert_eq!(climb(1000, 200), 984);
        assert_eq!(climb(210, 200), 200);
        assert_eq!(climb(500, 500), 500);
    }

    #[test]
    fn moving_it_looks_ahead_at_2_4_and_6_times_its_speed_never_under_itself() {
        let t = Heightmap::new(128);
        let mut b = Vehicle::new(
            VehicleKind::Balloon,
            TribeId::Blue,
            (10 * 512 + 500, 10 * 512 + 256),
            Angle::ZERO,
        );
        let under = |c: (i32, i32)| {
            if c == (10, 10) {
                HOVER_OVER_TALL
            } else {
                HOVER
            }
        };
        assert_eq!(
            b.float_target(&t, under),
            HOVER_OVER_TALL,
            "still: under itself"
        );
        b.speed = CRUISE;
        assert_eq!(
            b.float_target(&t, under),
            HOVER,
            "moving: never under itself"
        );
        let far = |c: (i32, i32)| {
            if c == (12, 10) {
                HOVER_OVER_TALL
            } else {
                HOVER
            }
        };
        assert_eq!(b.float_target(&t, far), HOVER_OVER_TALL, "a tree 660 ahead");
    }

    #[test]
    fn a_click_on_the_shore_next_to_a_stopped_boat_gets_its_people_off() {
        let mut map = coast();
        let v = boat(&mut map, (C, C));
        let people = aboard(&mut map, v, 2);
        let shore = at((C - 1, C));
        let off = |units: &[UnitId]| {
            units
                .iter()
                .map(|&unit| Command::OrderUnit {
                    player: TribeId::Blue,
                    unit,
                    order: Order::GetOff,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(
            map.move_orders(TribeId::Blue, &people, shore),
            off(&people),
            "parked by the shore: those selected get off"
        );
        for c in map.move_orders(TribeId::Blue, &people[..1], shore) {
            map.apply(&c);
        }
        assert_eq!(
            map.unit(people[0]).unwrap().aboard,
            None,
            "the one selected is off"
        );
        assert_eq!(
            map.vehicle(v).unwrap().passengers,
            people[1..],
            "the other stays aboard"
        );
        let aboard = &people[1..];
        assert_eq!(
            map.move_orders(TribeId::Blue, aboard, at((C - 5, C))),
            vec![Command::MoveVehicle {
                player: TribeId::Blue,
                vehicle: v,
                to: at((C - 5, C))
            }],
            "too far: it goes"
        );
        assert_eq!(
            map.move_orders(TribeId::Blue, aboard, at((C + 1, C))),
            vec![Command::MoveVehicle {
                player: TribeId::Blue,
                vehicle: v,
                to: at((C + 1, C))
            }],
            "on the water: it goes"
        );
        map.vehicles.get_mut(v).unwrap().go(at((C, C + 10)));
        assert_eq!(
            map.move_orders(TribeId::Blue, aboard, shore),
            vec![Command::MoveVehicle {
                player: TribeId::Blue,
                vehicle: v,
                to: shore
            }],
            "moving: it turns back"
        );
    }

    #[test]
    fn a_brave_puts_his_wood_down_before_getting_on() {
        let mut map = coast();
        let v = boat(&mut map, (C, C));
        let brave = braves(&mut map, TribeId::Blue, 1)[0];
        map.unit_mut(brave).unwrap().carrying = 1;
        order(
            &mut map,
            TribeId::Blue,
            &[brave],
            Order::Board { vehicle: v },
        );
        assert!(until(&mut map, 300, |m| m
            .unit(brave)
            .unwrap()
            .aboard
            .is_some()));
        assert_eq!(map.unit(brave).unwrap().carrying, 0);
        let piece = map.wood.last().expect("left on the shore");
        assert!(map.ground().passable(
            Mobility::Walk,
            ((piece.x / 512) as i32, (piece.z / 512) as i32)
        ));
    }

    #[test]
    fn keeling_stops_on_its_side() {
        assert_eq!(keel(Angle::ZERO, Side::Port).signed(), -KEEL_STEP);
        assert_eq!(keel(Angle::new(508), Side::Starboard), KEEL_MAX);
        assert_eq!(keel(KEEL_MAX, Side::Starboard), KEEL_MAX);
        assert_eq!(keel(Angle::ZERO.turned(-508), Side::Port).signed(), -512);
    }

    #[test]
    fn a_passenger_sits_its_seat_s_height_over_the_vehicle() {
        let mut map = GameMap::sandbox_walk();
        let s = map.shaman_of(TribeId::Blue).unwrap();
        let (id, at) = (s.id, (s.x, s.z));
        let balloon = map.add_vehicle(Vehicle::new(
            VehicleKind::Balloon,
            Owner::Tribe(TribeId::Blue),
            at,
            crate::angle::Angle::ZERO,
        ));
        map.unit_mut(id).unwrap().aboard = Some(balloon);
        let v = map.vehicle(balloon).unwrap().altitude(&map.terrain);
        assert_eq!(map.altitude(map.unit(id).unwrap()), v + 60);
    }

    #[test]
    fn a_balloon_s_rider_holding_an_attack_rides_there_and_gets_off_near_it() {
        let mut map = coast();
        let v = map.add_vehicle(Vehicle::new(
            VehicleKind::Balloon,
            TribeId::Blue,
            at((C - 30, C)),
            Angle::ZERO,
        ));
        let rider = aboard(&mut map, v, 1)[0];
        let foe = map
            .spawn(TribeId::Red, UnitKind::Brave, at((C - 30, C + 20)))
            .id;
        map.apply(&Command::OrderUnit {
            player: TribeId::Blue,
            unit: rider,
            order: Order::Attack {
                target: crate::unit::Target::Unit(foe),
            },
        });
        run(&mut map, 3);
        assert_eq!(
            map.unit(rider).unwrap().aboard,
            Some(v),
            "aboard on the way"
        );
        let off = (0..1500).find(|_| {
            map.tick();
            map.unit(rider).unwrap().aboard.is_none()
        });
        assert!(off.is_some(), "off near the target");
        let d = torus_delta(map.unit(rider).unwrap().z, at((C - 30, C + 20)).1).unsigned_abs();
        assert!(d <= 2 * RIDER_OFF as u32, "{d}");
        let attacks = (0..30).any(|_| {
            map.tick();
            matches!(
                map.unit(rider).map(|u| u.action),
                Some(Action::Attacking { .. }) | None
            )
        });
        assert!(attacks, "then goes at it");
    }

    #[test]
    fn a_boat_s_rider_holding_an_attack_lands_once_it_stops_by_the_shore() {
        let mut map = coast();
        let b = boat(&mut map, (C + 10, C));
        let rider = aboard(&mut map, b, 1)[0];
        let foe = map.spawn(TribeId::Red, UnitKind::Brave, at((C - 6, C))).id;
        map.apply(&Command::OrderUnit {
            player: TribeId::Blue,
            unit: rider,
            order: Order::Attack {
                target: crate::unit::Target::Unit(foe),
            },
        });
        let landed = (0..1500).any(|_| {
            map.tick();
            map.unit(rider)
                .is_some_and(|u| u.aboard.is_none() && u.x / 512 < C as u16)
        });
        assert!(landed);
    }
}
