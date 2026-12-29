//! Buildings standing on the map, loaded from the level things (kind 2), and their construction
//! state (docs/specs/buildings.md "Construction"): wood used, footprint flattened, dismantling,
//! people inside and being attacked. Braves build it (`crate::work`). A vault of knowledge has its
//! own state (`crate::vault`).

use crate::id::Id;
use crate::spell_book::SpellKind;
use crate::tribes::Owner;
use crate::vault::Vault;
use pop3_format::Level;
use pop3_format::level::KIND_BUILDING;

/// Building types by thing model, as numbered in the original's scripts (`M_BUILDING_*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum BuildingKind {
    /// Villager hut, size 1-3 (models 1-3).
    Hut {
        size: u8,
    },
    DrumTower,
    /// Trains preachers.
    Temple,
    SpyTraining,
    WarriorTraining,
    FirewarriorTraining,
    Reconversion,
    WallPiece,
    Gate,
    BoatHut,
    AirshipHut,
    GuardPost,
    /// Vault of knowledge: worshipped to learn a spell or a building.
    Vault,
    Prison,
    /// A model not known yet.
    Other(u8),
}

/// A building's footprint in its own frame (facing 0), world units: half size and centre shift
/// along x and z. Measured from the original objects; a boat hut's jetty is left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Footprint {
    pub half: (i32, i32),
    pub offset: (i32, i32),
}

const fn footprint(half: (i32, i32), offset: (i32, i32)) -> Footprint {
    Footprint { half, offset }
}

impl BuildingKind {
    /// The ground it stands on (levelled when the map loads).
    pub fn footprint(self) -> Footprint {
        match self {
            BuildingKind::Hut { .. } => footprint((600, 600), (0, 0)),
            BuildingKind::DrumTower => footprint((360, 360), (0, 0)),
            BuildingKind::Temple => footprint((800, 950), (0, -146)),
            BuildingKind::SpyTraining => footprint((370, 370), (0, 0)),
            BuildingKind::WarriorTraining => footprint((600, 600), (44, 0)),
            BuildingKind::FirewarriorTraining => footprint((795, 765), (0, 0)),
            BuildingKind::BoatHut => footprint((600, 446), (0, -66)),
            BuildingKind::AirshipHut => footprint((1037, 700), (358, 0)),
            BuildingKind::Vault => footprint((540, 556), (0, 44)),
            BuildingKind::Prison => footprint((560, 560), (30, 30)),
            _ => footprint((410, 410), (0, 0)),
        }
    }

    /// From its stored cell corner to its centre, world units on both axes, whatever the facing: the
    /// levels are flat over vertices -1..+2 around huts, temple, training and airship huts, 0..+1
    /// for drum towers and boat huts, -2..+3 for vault and prison (all half a cell off), and 0..+2
    /// for the spy hut (a whole cell off).
    pub fn centre_shift(self) -> u16 {
        match self {
            BuildingKind::SpyTraining => 512,
            _ => 256,
        }
    }

    pub fn from_model(model: u8) -> Self {
        match model {
            1..=3 => BuildingKind::Hut { size: model },
            4 => BuildingKind::DrumTower,
            5 => BuildingKind::Temple,
            6 => BuildingKind::SpyTraining,
            7 => BuildingKind::WarriorTraining,
            8 => BuildingKind::FirewarriorTraining,
            9 => BuildingKind::Reconversion,
            10 => BuildingKind::WallPiece,
            11 => BuildingKind::Gate,
            13 | 14 => BuildingKind::BoatHut,
            15 | 16 => BuildingKind::AirshipHut,
            17 => BuildingKind::GuardPost,
            18 => BuildingKind::Vault,
            19 => BuildingKind::Prison,
            m => BuildingKind::Other(m),
        }
    }

    /// Its thing model (the first one where two share a kind), `from_model`'s inverse.
    pub fn model(self) -> u8 {
        match self {
            BuildingKind::Hut { size } => size,
            BuildingKind::DrumTower => 4,
            BuildingKind::Temple => 5,
            BuildingKind::SpyTraining => 6,
            BuildingKind::WarriorTraining => 7,
            BuildingKind::FirewarriorTraining => 8,
            BuildingKind::Reconversion => 9,
            BuildingKind::WallPiece => 10,
            BuildingKind::Gate => 11,
            BuildingKind::BoatHut => 13,
            BuildingKind::AirshipHut => 15,
            BuildingKind::GuardPost => 17,
            BuildingKind::Vault => 18,
            BuildingKind::Prison => 19,
            BuildingKind::Other(m) => m,
        }
    }

    pub fn name(self) -> String {
        match self {
            BuildingKind::Hut { size } => format!("Hut {size}"),
            BuildingKind::DrumTower => "Drum tower".into(),
            BuildingKind::Temple => "Temple".into(),
            BuildingKind::SpyTraining => "Spy hut".into(),
            BuildingKind::WarriorTraining => "Warrior hut".into(),
            BuildingKind::FirewarriorTraining => "Firewarrior hut".into(),
            BuildingKind::Reconversion => "Reconversion".into(),
            BuildingKind::WallPiece => "Wall".into(),
            BuildingKind::Gate => "Gate".into(),
            BuildingKind::BoatHut => "Boat hut".into(),
            BuildingKind::AirshipHut => "Airship hut".into(),
            BuildingKind::GuardPost => "Guard post".into(),
            BuildingKind::Vault => "Vault of knowledge".into(),
            BuildingKind::Prison => "Prison".into(),
            BuildingKind::Other(m) => format!("Building {m}"),
        }
    }

    /// Pieces of wood it takes to build, from the original game (any hut size: 3); 0 for kinds
    /// never built (reincarnation site, vault, prison, unknown...).
    pub const fn default_wood_cost(self) -> u8 {
        match self {
            BuildingKind::Hut { .. } => 3,
            BuildingKind::DrumTower | BuildingKind::BoatHut => 5,
            BuildingKind::Temple
            | BuildingKind::SpyTraining
            | BuildingKind::WarriorTraining
            | BuildingKind::FirewarriorTraining => 8,
            BuildingKind::AirshipHut => 11,
            // Never built by anyone: only for how many burns they stand (rev/spells.md "Burning building" [exe]).
            BuildingKind::WallPiece => 2,
            BuildingKind::Gate => 5,
            _ => 0,
        }
    }

    /// Whether it never burns: the library (vault of knowledge) and the prison (a building-type flag,
    /// rev/fire.md "Burning building").
    pub fn fireproof(self) -> bool {
        matches!(self, BuildingKind::Vault | BuildingKind::Prison)
    }

    /// People it holds inside: huts 3, 4, 5 by size (huts-and-training.md), a drum tower one
    /// (buildings.md "Towers"), a training unit its trainee (`crate::training`), a vehicle hut its crew
    /// (`crate::vehicle::VehicleKind::crew`); 0 for the others.
    pub fn capacity(self) -> u8 {
        match self {
            BuildingKind::Hut { size } => 2 + size.clamp(1, 3),
            BuildingKind::DrumTower
            | BuildingKind::Temple
            | BuildingKind::SpyTraining
            | BuildingKind::WarriorTraining
            | BuildingKind::FirewarriorTraining => 1,
            BuildingKind::BoatHut | BuildingKind::AirshipHut => {
                crate::vehicle::VehicleKind::made_by(self)
                    .map_or(0, crate::vehicle::VehicleKind::crew)
            }
            _ => 0,
        }
    }

    /// Most braves on its roster at once: braves sent by hand join up to it, the next only walk to the site
    /// (rev/buildings.md "Repairs: who rebuilds a damaged building", type +0x14 by model 1-16).
    pub fn max_braves(self) -> u8 {
        self.roster_caps().0
    }

    /// Most braves an idle brave still joins it by itself at (same section, type +0x16).
    pub fn max_joiners(self) -> u8 {
        self.roster_caps().1
    }

    /// Its (hand-sent, idle) roster caps: the type table by model 1-16; past it, a kind with wood the warrior hut's
    /// [guess], none for the rest.
    fn roster_caps(self) -> (u8, u8) {
        const HAND: [u8; 16] = [6, 8, 10, 12, 20, 16, 16, 16, 20, 2, 12, 20, 16, 16, 16, 16];
        const IDLE: [u8; 16] = [4, 6, 8, 9, 14, 12, 12, 12, 14, 2, 9, 14, 12, 12, 12, 12];
        match self.model() as usize {
            m @ 1..=16 => (HAND[m - 1], IDLE[m - 1]),
            _ if self.default_wood_cost() > 0 => (16, 12),
            _ => (0, 0),
        }
    }
}

/// Where a building is in its life, worked out from its state (`Building::stage`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Stage {
    /// Placed, footprint not flat yet: drawn as a mark on the ground, can be cancelled.
    Blueprint,
    /// Flat: a wooden structure turning into the building, `used` of `of` pieces in (also a
    /// damaged building being repaired).
    UnderConstruction {
        used: u8,
        of: u8,
    },
    Built,
    /// Being taken apart, `used` of `of` pieces still in.
    Dismantling {
        used: u8,
        of: u8,
    },
}

/// How far (world units) past its door side wood is piled.
pub const DOOR_GAP: i32 = 200;
/// The same for the kinds whose door would then be in their own walls at some facing: their shapes' door points, 1024
/// from the centre for a boat hut and a vault, 960 for a prison [files].
const FAR_DOOR_GAP: i32 = 512;
const PRISON_DOOR_GAP: i32 = 430;

/// The levelled ground is never lower than this: a building placed on the shore stands on land.
pub const MIN_GROUND: u16 = 64;

/// Its door and the point a person walking in steps to, world offsets from its centre as it is turned: the install's
/// shape's (`building_shape::ShapeTable::entry_of`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Entry {
    pub door: (i32, i32),
    pub walk_in: (i32, i32),
}

/// A building's stable id (`GameMap::new_id_of`).
pub type BuildingId = Id<Building>;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Building {
    /// Given by `GameMap::add_building`, never twice on a map (0 until then).
    pub id: BuildingId,
    pub kind: BuildingKind,
    /// Tribe 0-3, or `Owner::Wild` (other values as found in the level — a vault of knowledge, say).
    pub owner: Owner,
    /// World units, as placed in the level: a cell corner (`centre` is where it stands).
    pub x: u16,
    pub z: u16,
    /// Eighths of a turn (`Thing::facing`).
    pub facing: u8,
    /// A villager hut's style, 0-2 (`hut_style`), kept when it grows; 0 for any other kind.
    #[serde(default)]
    pub style: u8,
    /// Pieces of wood built in, up to `cost`.
    pub used: u8,
    /// Pieces of wood it takes (`Balance::wood`, set by `GameMap::add_building`; its kind's default until then).
    pub cost: u8,
    /// Footprint flattened: no longer a blueprint.
    pub flat: bool,
    pub dismantling: bool,
    /// Units standing inside (a busy hut smokes), counted each tick (`GameMap::count_inside`).
    pub inside: u8,
    /// Ticks its walls still shake for, after being hit (0: not attacked).
    pub shaking: u16,
    /// Wear from attackers, towards its next lost piece of wood (`crate::wreck`).
    pub wear: u16,
    /// While it runs, nobody repairs it (`wreck::REPAIR_DELAY`).
    pub repair_delay: Option<crate::time::Countdown>,
    /// When one of its people was last pulled out by an attacker (wreck.rs).
    #[serde(default)]
    pub pulled: Option<crate::time::Tick>,
    /// Its fire, while it burns (`crate::fire`).
    pub burning: Option<crate::time::Countdown>,
    /// The tribe that set it alight, kept past the fire itself (never cleared back to `None`),
    /// same persistence as a unit's own `last_attacker`/`death_cause` (`hurt.rs`): `stats[tribe][7]`
    /// [exe] reads it when the fire finishes the building off (`crate::fire`).
    pub ignited_by: Option<Owner>,
    /// Pieces of wood brought to the pile by its door, not built in yet.
    pub stock: u8,
    /// Height its footprint is flattened to: a blueprint's (the average when placed, at least
    /// `MIN_GROUND`), then, once built, its foundation's own base (`crate::foundation`, recomputed
    /// periodically from the ground's current average - or, a water-sited kind, just clamped to
    /// `foundation::WATER_BASE_MIN`, never averaged).
    pub level: u16,
    /// On its way out from its own foundation check (`crate::foundation`), not combat or fire -
    /// never both. No orders reach it, no wear, no construction, no further foundation check.
    pub collapse: Option<crate::foundation::Collapse>,
    /// A vault of knowledge's reward and phase; None for every other building.
    pub vault: Option<Vault>,
    /// What a training unit makes from stored mana (`crate::production`); None for the others.
    pub production: Option<crate::production::Production>,
    /// A training unit's queue, head first (`crate::training`).
    pub queue: Vec<crate::unit::UnitId>,
    /// The rank each of the queue stands at, catching up with its place in it (`training::move_up`).
    #[serde(default)]
    pub queue_ranks: Vec<crate::training::Rank>,
    /// Its queue's spots by rank, as found on the ground of `spots_on` (`GameMap::queue_spots`): extended as the
    /// queue grows, found again when the ground changes.
    pub queue_spots: Vec<(u16, u16)>,
    pub spots_on: Option<(u32, u32)>,
    /// Those let into a training unit and walking in, not inside yet (`crate::training`).
    pub admitted: Vec<crate::unit::UnitId>,
    /// Turns before a training unit lets the next of its queue in (`training::ADMIT_GAP`, `LEFT_GAP`).
    pub admit_gate: u8,
    /// Turns since a vehicle hut last sent one of its crew for wood, or since one settled in idle (vehicle.rs).
    pub crew_wait: u16,
    /// A hut's own breeding progress (the tooltip's green bar), huts-and-training.md rule 5: towards a fresh
    /// brave at its door. Always 0 for every other kind.
    pub breed: u16,
    /// A hut's own growth progress (the tooltip's red bar), rule 6: towards the next size. Always 0 for every
    /// other kind, and never moves for an already-large hut (no next size).
    pub grow: u16,
    /// A hut's last pre-gathering found no tree (rev/buildings.md "Who builds the next size": "no wood nearby").
    #[serde(default)]
    pub no_wood_nearby: bool,
    /// Checks in a row (`work::PLAN_CHECK`) that found nobody working on it, still a plan.
    #[serde(default)]
    pub unattended: u8,
    /// The computer's checks of it in a row with fewer than 2 builders on it (`GameMap::ai_send_builders`).
    #[serde(default)]
    pub ai_short: u8,
    /// Its shape's own door and walk-in points, None without the install (`GameMap::fit_entry`).
    #[serde(default)]
    pub entry: Option<Entry>,
}

/// What a vault of knowledge teaches the tribe praying at it, from the level.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Reward {
    /// A spell, known from now on.
    Spell(SpellKind),
    Building(BuildingKind),
    /// One cast of a spell (a "once" discovery).
    OneShot(SpellKind),
    /// One placement of a building (a "once" discovery).
    OneShotBuilding(BuildingKind),
    /// Mana (no mana in the simulation yet: only logged).
    Mana(u32),
    /// Effect 81 "reveal fog area" on that cell (`fog::Fog::reveal_area`).
    RevealFog {
        cell: (i32, i32),
    },
    /// An effect a trigger creates that a spell makes too (volcano, lightning, land bridge...): that spell's
    /// effect for the tribe, at the effect's place (`GameMap::release`: no shaman, mana or range needed).
    Cast(crate::spell::Spell),
    /// Effect 92 "fill spell one-shots": every spell the tribe knows at full charges, or a computer tribe's bank
    /// at `MAX_MANA` (rev/worship.md "Worship: totem re-arm, head damage, gift effects, cinematic, prison").
    FillSpells,
    /// Effect 5 "burn cell" on that cell: what burns there catches fire (`GameMap::burn_cell_at`; level 9 puts
    /// them on the trees round a totem).
    BurnCell {
        cell: (i32, i32),
    },
    /// Effect 39 "explosion 2" there: cosmetic, no damage (`blast::EXPLOSION_2_TICKS`).
    Explosion {
        at: (u16, u16),
    },
    /// Effects 0x4F, 0x4B and 0x55: a smoke that stays there (`ground_smoke`).
    Smoke {
        kind: crate::ground_smoke::SmokeKind,
        at: (u16, u16),
    },
    /// Effect 88 "teleport": the tribe's shaman teleports there.
    Teleport {
        to: (u16, u16),
    },
    /// A stone head (and its trigger) a trigger creates: the dormant totem standing there rises.
    WakeTotem {
        at: (u16, u16),
    },
    /// A person a trigger creates; `owner` None: the tribe the gift goes to (`CreatePlayerOwned`).
    Person {
        kind: crate::unit::UnitKind,
        owner: Option<crate::tribes::Owner>,
        at: (u16, u16),
    },
    /// A finished building a trigger creates.
    PlaceBuilding {
        kind: BuildingKind,
        owner: Option<crate::tribes::Owner>,
        at: (u16, u16),
        facing: u8,
    },
    /// A vehicle a trigger creates.
    Vehicle {
        kind: crate::vehicle::VehicleKind,
        owner: Option<crate::tribes::Owner>,
        at: (u16, u16),
    },
    /// Effect 90 "atlantis invoke": the level's sunken island comes up, now the tribe's (`crate::sunken`).
    RaiseIsland,
    /// Effect 91 "statue to AoD" at that place: the statue angel and its squadron (`crate::statue_angel`).
    StatueAngel {
        at: (u16, u16),
    },
    /// A trigger target not handled yet (an effect, a revealed thing, a vehicle...): its thing kind
    /// and model, only logged.
    Unhandled {
        kind: u8,
        model: u8,
    },
}

/// A villager hut's style, one of the 3 its objects come in (rev/buildings.md "Building placement: spacing, facing,
/// footprints, styles, add-ons": `rand % 3` when the hut is created, not stored in the level, so re-rolled at every
/// load) [ours: drawn from its id rather than the game's random numbers, so adding a hut changes nothing else].
pub fn hut_style(id: BuildingId) -> u8 {
    (id.raw().wrapping_mul(2_654_435_761) >> 16) as u8 % 3
}

impl Building {
    /// A finished building, as the levels store them.
    pub fn new(kind: BuildingKind, owner: impl Into<Owner>, x: u16, z: u16, facing: u8) -> Self {
        let owner = owner.into();
        Building {
            id: Id::from_raw(0),
            kind,
            owner,
            x,
            z,
            facing,
            style: 0,
            used: kind.default_wood_cost(),
            cost: kind.default_wood_cost(),
            flat: true,
            dismantling: false,
            inside: 0,
            shaking: 0,
            wear: 0,
            repair_delay: None,
            pulled: None,
            burning: None,
            ignited_by: None,
            stock: 0,
            level: 0,
            collapse: None,
            vault: (kind == BuildingKind::Vault)
                .then(|| Vault::new(None, crate::vault::DEFAULT_PRAY_TIME)),
            production: None,
            queue: Vec::new(),
            queue_ranks: Vec::new(),
            queue_spots: Vec::new(),
            spots_on: None,
            admitted: Vec::new(),
            admit_gate: 0,
            crew_wait: 0,
            breed: 0,
            grow: 0,
            no_wood_nearby: false,
            unattended: 0,
            ai_short: 0,
            entry: None,
        }
    }

    /// A blueprint just placed: nothing flattened nor built yet.
    pub fn site(kind: BuildingKind, owner: impl Into<Owner>, x: u16, z: u16, facing: u8) -> Self {
        Building {
            used: 0,
            flat: false,
            ..Building::new(kind, owner, x, z, facing)
        }
    }

    /// Its build stage as the original counts it: 0 (nothing in) to 4 (finished), by the wood in it.
    pub fn build_stage(&self) -> u8 {
        match self.cost {
            0 => 4,
            of => (4 * self.used.min(of) as u16 / of as u16) as u8,
        }
    }

    pub fn stage(&self) -> Stage {
        let of = self.cost;
        let used = self.used.min(of);
        if !self.flat {
            Stage::Blueprint
        } else if self.dismantling {
            Stage::Dismantling { used, of }
        } else if used < of {
            Stage::UnderConstruction { used, of }
        } else {
            Stage::Built
        }
    }

    /// A blueprint placed on `terrain`: its footprint will be flattened to its average height.
    pub fn placed(
        kind: BuildingKind,
        owner: impl Into<Owner>,
        x: u16,
        z: u16,
        facing: u8,
        terrain: &crate::terrain::Heightmap,
    ) -> Self {
        let site = Building::site(kind, owner, x, z, facing);
        let points = site.ground_points();
        let sum: u32 = points.iter().map(|&(x, z)| terrain.get(x, z) as u32).sum();
        let level = ((sum / points.len().max(1) as u32) as u16).max(MIN_GROUND);
        Building { level, ..site }
    }

    /// Wood brought to it: on the pile and built in.
    pub fn delivered(&self) -> u8 {
        self.stock + self.used
    }

    /// Pieces of wood still to bring: one while it is flattened (brought meanwhile, as in the game),
    /// then the rest of its cost.
    pub fn wood_wanted(&self) -> u8 {
        let needed = if self.flat {
            self.cost
        } else {
            1.min(self.cost)
        };
        needed.saturating_sub(self.delivered())
    }

    /// The height points of its footprint (cells, unwrapped), as `flatten` levels them.
    pub fn ground_points(&self) -> Vec<(i32, i32)> {
        let f = self.kind.footprint();
        crate::terrain::Heightmap::rect_points(self.centre(), f.half, f.offset, self.facing / 2).0
    }

    /// The cells (wrapped on a map of `size` cells) whose centre its footprint covers: its walls.
    pub fn walled_cells(&self, size: i32) -> Vec<(i32, i32)> {
        let f = self.kind.footprint();
        let r =
            (f.half.0.abs() + f.offset.0.abs()).max(f.half.1.abs() + f.offset.1.abs()) / 512 + 1;
        let (cx, cz) = self.centre();
        let (cx, cz) = (cx as i32 / 512, cz as i32 / 512);
        (cz - r..=cz + r)
            .flat_map(|z| (cx - r..=cx + r).map(move |x| (x.rem_euclid(size), z.rem_euclid(size))))
            .filter(|&c| self.covers(crate::slots::cell_centre(c), 0))
            .collect()
    }

    /// A point of its own frame (world units from its centre, facing 0) on the map.
    pub fn local_point(&self, local: (i32, i32)) -> (u16, u16) {
        let (cx, cz) = self.centre();
        let (wx, wz) = crate::terrain::to_world(local, self.facing / 2);
        (cx.wrapping_add(wx as u16), cz.wrapping_add(wz as u16))
    }

    /// Where its fires stand while it burns (rev/combat.md "Burning, flooding, attacks and moving ground": one per fire
    /// point of its shape, 6 at most) [guess: the points, 6 round a large footprint, 2 across a small one].
    pub fn fire_points(&self) -> Vec<(u16, u16)> {
        const AT: [(i32, i32); 6] = [(-1, -1), (1, 1), (1, -1), (-1, 1), (0, 1), (0, -1)];
        let f = self.kind.footprint();
        let n = if f.half.0.max(f.half.1) < 512 { 2 } else { 6 };
        AT[..n]
            .iter()
            .map(|&(x, z)| {
                self.local_point((
                    f.offset.0 + x * f.half.0 * 3 / 4,
                    f.offset.1 + z * f.half.1 * 3 / 4,
                ))
            })
            .collect()
    }

    /// `door` in its own frame.
    pub fn local_door(&self) -> (i32, i32) {
        if let Some(entry) = self.entry {
            return crate::terrain::to_local(entry.door, self.facing / 2);
        }
        let f = self.kind.footprint();
        let gap = match self.kind {
            BuildingKind::BoatHut | BuildingKind::Vault => FAR_DOOR_GAP,
            BuildingKind::Prison => PRISON_DOOR_GAP,
            _ => DOOR_GAP,
        };
        (f.offset.0, f.offset.1 - f.half.1 - gap)
    }

    /// Just outside its door, on its local -z side: its shape's door point, else the middle of that side.
    pub fn door(&self) -> (u16, u16) {
        self.local_point(self.local_door())
    }

    /// Its shape's walk-in point, else the middle of its footprint: where a person walking in by the door steps to
    /// and where a spell aimed at it lands (rev/combat.md "Attacking a building", the walk-in point; rev/spells.md "A
    /// hovered building").
    pub fn middle(&self) -> (u16, u16) {
        let local = self.entry.map_or(self.kind.footprint().offset, |e| {
            crate::terrain::to_local(e.walk_in, self.facing / 2)
        });
        self.local_point(local)
    }

    /// Where the `k`-th piece of its pile lies, around the door (for drawing).
    pub fn pile_point(&self, k: u8) -> (u16, u16) {
        let door = self.local_door();
        let (col, row) = ((k % 3) as i32 - 1, (k / 3) as i32);
        self.local_point((door.0 + col * 110, door.1 - row * 90))
    }

    /// Its centre in world units (`BuildingKind::centre_shift` off the stored corner, wrapping).
    pub fn centre(&self) -> (u16, u16) {
        let shift = self.kind.centre_shift();
        (self.x.wrapping_add(shift), self.z.wrapping_add(shift))
    }

    /// Whether the world point `(x, z)` is on its footprint, grown by `margin` world units (wraps).
    pub fn covers(&self, (x, z): (u16, u16), margin: i32) -> bool {
        let (cx, cz) = self.centre();
        let (lx, lz) = crate::terrain::to_local(
            (
                crate::unit::torus_delta(cx, x),
                crate::unit::torus_delta(cz, z),
            ),
            self.facing / 2,
        );
        let f = self.kind.footprint();
        (lx - f.offset.0).abs() <= f.half.0 + margin && (lz - f.offset.1).abs() <= f.half.1 + margin
    }

    /// Levels its footprint above the sea (`Heightmap::level_rect`) around its centre, turned with
    /// its facing.
    pub fn flatten(&self, terrain: &mut crate::terrain::Heightmap) -> crate::terrain::DirtyRect {
        let f = self.kind.footprint();
        terrain.level_rect(self.centre(), f.half, f.offset, self.facing / 2, MIN_GROUND)
    }
}

/// The level's buildings, in thing order; not those a trigger creates (`totem::targeted`).
pub fn buildings_from_level(level: &Level) -> Vec<Building> {
    let targeted = crate::totem::targeted(level);
    level
        .things
        .iter()
        .filter(|t| t.kind == KIND_BUILDING && !targeted.contains(&t.slot))
        .map(|t| {
            let kind = BuildingKind::from_model(t.model);
            let vault = (kind == BuildingKind::Vault).then(|| Vault::from_level(level, t));
            Building {
                vault,
                ..Building::new(kind, Owner::from_u8(t.owner), t.x, t.z, t.facing())
            }
        })
        .collect()
}

use pop3_format::catalog;

/// The original object drawing a building of `owner`, a villager hut in its `style` (`Building::style`), None if not
/// identified (neutral buildings take the blue version).
pub fn building_object(kind: BuildingKind, owner: Owner, style: u8) -> Option<usize> {
    let tribe = owner
        .tribe()
        .unwrap_or(crate::tribes::TribeId::Blue)
        .as_u8();
    Some(match kind {
        BuildingKind::Hut { size } => catalog::villager_hut(style, tribe, size),
        BuildingKind::DrumTower => catalog::Building::DrumTower.object(tribe),
        BuildingKind::Temple => catalog::Building::PrayerHut.object(tribe),
        BuildingKind::SpyTraining => catalog::Building::SpyHut.object(tribe),
        BuildingKind::WarriorTraining => catalog::Building::WarriorTraining.object(tribe),
        BuildingKind::FirewarriorTraining => catalog::Building::FirewarriorTraining.object(tribe),
        BuildingKind::BoatHut => catalog::Building::BoatHut.object(tribe),
        BuildingKind::AirshipHut => catalog::Building::AirshipHut.object(tribe),
        BuildingKind::Vault => catalog::KNOWLEDGE_PYRAMID,
        BuildingKind::Prison => catalog::PRISON,
        BuildingKind::Reconversion
        | BuildingKind::WallPiece
        | BuildingKind::Gate
        | BuildingKind::GuardPost
        | BuildingKind::Other(_) => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tribes::TribeId;
    use pop3_format::level::{DAT_SIZE, KIND_PERSON, KIND_SPELL};

    #[test]
    fn its_middle_is_on_it_and_its_door_is_not() {
        for model in 1..=19 {
            for facing in [0, 2, 4, 6] {
                let b = Building::new(
                    BuildingKind::from_model(model),
                    TribeId::Red,
                    40 * 512,
                    40 * 512,
                    facing,
                );
                assert!(b.covers(b.middle(), 0), "model {model} facing {facing}");
                assert!(!b.covers(b.door(), 0), "model {model} facing {facing}");
            }
        }
    }

    #[test]
    fn models_to_kinds_and_names() {
        assert_eq!(BuildingKind::from_model(2), BuildingKind::Hut { size: 2 });
        assert_eq!(BuildingKind::from_model(4), BuildingKind::DrumTower);
        assert_eq!(
            (BuildingKind::from_model(13), BuildingKind::from_model(14)),
            (BuildingKind::BoatHut, BuildingKind::BoatHut)
        );
        assert_eq!(BuildingKind::from_model(42), BuildingKind::Other(42));
        for model in 1..=40 {
            let kind = BuildingKind::from_model(model);
            assert_eq!(BuildingKind::from_model(kind.model()), kind);
        }
        assert_eq!(BuildingKind::Hut { size: 3 }.name(), "Hut 3");
        assert_eq!(BuildingKind::Other(42).name(), "Building 42");
    }

    #[test]
    fn only_building_things_become_buildings() {
        let mut d = vec![0u8; DAT_SIZE];
        let base = 81_987;
        d[base..base + 7].copy_from_slice(&[4, KIND_BUILDING, 2, 0x00, 0x0a, 0x00, 0x14]);
        d[base + 8] = 6;
        d[base + 55..base + 62].copy_from_slice(&[2, KIND_PERSON, 0, 0x00, 0x01, 0x00, 0x01]);
        let b = buildings_from_level(&Level::parse(&d).unwrap());
        assert_eq!(
            b,
            vec![Building::new(
                BuildingKind::DrumTower,
                TribeId::Yellow,
                0x0a00,
                0x1400,
                6
            )]
        );
    }

    /// Level bytes with `things` (raw records, each from slot 0 on) in place.
    fn level_with(things: &[[u8; 55]]) -> Level {
        let mut d = vec![0u8; DAT_SIZE];
        for (i, t) in things.iter().enumerate() {
            d[81_987 + i * 55..][..55].copy_from_slice(t);
        }
        Level::parse(&d).unwrap()
    }

    /// A thing record: model, kind, owner, cell, then `extra` bytes from offset 7.
    fn thing(model: u8, kind: u8, owner: u8, (cx, cz): (u16, u16), extra: &[u8]) -> [u8; 55] {
        let mut t = [0u8; 55];
        let (x, z) = (
            (cx * 512 + 256).to_le_bytes(),
            (cz * 512 + 256).to_le_bytes(),
        );
        t[..7].copy_from_slice(&[model, kind, owner, x[0], x[1], z[0], z[1]]);
        t[7..7 + extra.len()].copy_from_slice(extra);
        t
    }

    /// A trigger of `trigger_type` on `cell` activating the thing in 1-based `slot`.
    fn trigger(cell: (u16, u16), trigger_type: u8, slot: u8) -> [u8; 55] {
        let mut t = thing(6, 6, 0, cell, &[trigger_type, 1, 0, 1, 1, 0, slot]);
        t[33..35].copy_from_slice(&100u16.to_le_bytes());
        t
    }

    /// A permanent discovery of a thing `kind` / `model`.
    fn discovery(kind: u8, model: u8) -> [u8; 55] {
        thing(2, 6, 255, (0, 0), &[kind, model, 1, 1])
    }

    #[test]
    fn a_vault_knows_what_its_library_trigger_teaches() {
        let vault = thing(18, KIND_BUILDING, 255, (113, 62), &[]);
        let level = level_with(&[vault, trigger((113, 62), 4, 3), discovery(KIND_BUILDING, 5)]);
        let b = buildings_from_level(&level);
        assert_eq!(b[0].kind, BuildingKind::Vault);
        assert_eq!(
            b[0].vault.unwrap().reward,
            Some(Reward::Building(BuildingKind::Temple)),
            "level 3's vault teaches the temple"
        );
        assert_eq!(b[0].vault.unwrap().pray_time, 100, "the trigger's PrayTime");
        let spell = level_with(&[
            vault,
            discovery(KIND_SPELL, SpellKind::Swarm.model()),
            trigger((113, 62), 4, 2),
        ]);
        assert_eq!(
            buildings_from_level(&spell)[0].vault.unwrap().reward,
            Some(Reward::Spell(SpellKind::Swarm))
        );
    }

    #[test]
    fn only_a_library_trigger_on_the_vaults_cell_counts() {
        let vault = thing(18, KIND_BUILDING, 255, (113, 62), &[]);
        let elsewhere = level_with(&[
            vault,
            trigger((114, 62), 4, 3),
            discovery(KIND_SPELL, SpellKind::Swarm.model()),
        ]);
        assert_eq!(
            buildings_from_level(&elsewhere)[0]
                .vault
                .and_then(|v| v.reward),
            None,
            "next cell"
        );
        let proximity = level_with(&[
            vault,
            trigger((113, 62), 0, 3),
            discovery(KIND_SPELL, SpellKind::Swarm.model()),
        ]);
        assert_eq!(
            buildings_from_level(&proximity)[0]
                .vault
                .and_then(|v| v.reward),
            None,
            "not a library trigger"
        );
        let hut = level_with(&[
            thing(1, KIND_BUILDING, 0, (113, 62), &[]),
            trigger((113, 62), 4, 3),
            discovery(KIND_SPELL, SpellKind::Swarm.model()),
        ]);
        assert_eq!(
            buildings_from_level(&hut)[0].vault.and_then(|v| v.reward),
            None,
            "only vaults teach"
        );
    }

    #[test]
    fn costs_from_the_original() {
        let wood: Vec<u8> = crate::build_book::BUILDABLE
            .iter()
            .map(|k| k.default_wood_cost())
            .collect();
        assert_eq!(wood, [3, 5, 8, 8, 8, 8, 5, 11]);
        let braves: Vec<u8> = crate::build_book::BUILDABLE
            .iter()
            .map(|k| k.max_braves())
            .collect();
        assert_eq!(braves, [6, 12, 20, 16, 16, 16, 16, 16]);
        let sizes = [1, 2, 3].map(|size| BuildingKind::Hut { size });
        assert_eq!(sizes.map(|k| k.max_braves()), [6, 8, 10]);
        assert_eq!(sizes.map(|k| k.max_joiners()), [4, 6, 8]);
        assert_eq!(BuildingKind::WarriorTraining.max_joiners(), 12);
        assert_eq!(BuildingKind::Hut { size: 3 }.default_wood_cost(), 3);
        assert_eq!(
            (
                BuildingKind::Vault.default_wood_cost(),
                BuildingKind::Vault.max_braves()
            ),
            (0, 0),
            "never built"
        );
    }

    #[test]
    fn stage_follows_the_state() {
        let site = Building::site(BuildingKind::DrumTower, TribeId::Blue, 0, 0, 0);
        assert_eq!(site.stage(), Stage::Blueprint);
        assert_eq!(
            Building {
                used: 1,
                ..site.clone()
            }
            .stage(),
            Stage::Blueprint,
            "wood brought while flattening"
        );
        let flat = Building {
            flat: true,
            ..site.clone()
        };
        assert_eq!(flat.stage(), Stage::UnderConstruction { used: 0, of: 5 });
        assert_eq!(
            Building {
                used: 5,
                ..flat.clone()
            }
            .stage(),
            Stage::Built
        );
        assert_eq!(
            Building {
                used: 3,
                dismantling: true,
                ..flat.clone()
            }
            .stage(),
            Stage::Dismantling { used: 3, of: 5 }
        );
        assert_eq!(
            Building::new(BuildingKind::Hut { size: 2 }, TribeId::Blue, 0, 0, 0).stage(),
            Stage::Built
        );
        assert_eq!(
            Building::new(BuildingKind::Vault, TribeId::Blue, 0, 0, 0).stage(),
            Stage::Built,
            "no wood cost"
        );
    }

    #[test]
    fn a_villager_hut_takes_one_of_three_styles_and_others_none() {
        let styles: std::collections::BTreeSet<u8> =
            (1..40).map(|i| hut_style(Id::from_raw(i))).collect();
        assert_eq!(styles, [0, 1, 2].into(), "all three come up");
        let mut map = crate::map::GameMap::sandbox_walk();
        let hut = map.add_building(Building::new(
            BuildingKind::Hut { size: 1 },
            TribeId::Blue,
            10 * 512,
            10 * 512,
            0,
        ));
        let temple = map.add_building(Building::new(
            BuildingKind::Temple,
            TribeId::Blue,
            30 * 512,
            10 * 512,
            0,
        ));
        assert_eq!(map.building(hut).unwrap().style, hut_style(hut));
        assert_eq!(map.building(temple).unwrap().style, 0);
    }

    #[test]
    fn covers_its_turned_footprint() {
        let temple = |facing| {
            Building::new(
                BuildingKind::Temple,
                TribeId::Blue,
                20 * 512,
                20 * 512,
                facing,
            )
        };
        let (cx, cz) = temple(0).centre();
        assert!(temple(0).covers((cx, cz), 0));
        assert!(
            temple(0).covers((cx, cz + 700), 0) && !temple(0).covers((cx + 900, cz), 0),
            "longer along z (950 x 800)"
        );
        assert!(
            temple(2).covers((cx + 800, cz), 0) && !temple(2).covers((cx, cz + 900), 0),
            "a quarter turn swaps them"
        );
        assert!(temple(0).covers((cx + 900, cz), 200), "margin");
    }

    #[test]
    fn a_placed_site_wants_one_piece_then_the_rest() {
        let mut t = crate::terrain::Heightmap::new(128);
        for (x, z) in [(20, 30), (21, 30), (20, 31), (21, 31)] {
            t.set(x, z, 200);
        }
        let site = Building::placed(
            BuildingKind::DrumTower,
            TribeId::Blue,
            20 * 512,
            30 * 512,
            0,
            &t,
        );
        assert_eq!(
            site.ground_points(),
            vec![(20, 30), (21, 30), (20, 31), (21, 31)],
            "the cell at the corner"
        );
        assert_eq!((site.level, site.stage()), (200, Stage::Blueprint));
        assert_eq!(site.wood_wanted(), 1, "one piece while flattening");
        assert_eq!(
            Building {
                stock: 1,
                ..site.clone()
            }
            .wood_wanted(),
            0
        );
        let flat = Building {
            flat: true,
            stock: 1,
            used: 2,
            ..site.clone()
        };
        assert_eq!((flat.delivered(), flat.wood_wanted()), (3, 2));
        assert_eq!(
            Building::placed(
                BuildingKind::DrumTower,
                TribeId::Blue,
                0,
                0,
                0,
                &crate::terrain::Heightmap::new(128)
            )
            .level,
            MIN_GROUND,
            "never sea"
        );
    }

    #[test]
    fn walls_under_the_footprint_the_door_outside() {
        let hut = Building::new(
            BuildingKind::Hut { size: 1 },
            TribeId::Blue,
            20 * 512,
            20 * 512,
            0,
        );
        let mut cells = hut.walled_cells(128);
        cells.sort();
        assert_eq!(
            cells,
            (19..=21)
                .flat_map(|x| (19..=21).map(move |z| (x, z)))
                .collect::<Vec<_>>(),
            "3 x 3 cells"
        );
        let door = hut.door();
        assert!(!cells.contains(&((door.0 / 512) as i32, (door.1 / 512) as i32)));
        assert_eq!(
            Building::new(BuildingKind::DrumTower, TribeId::Blue, 0, 0, 0).walled_cells(128),
            vec![(0, 0)],
            "wraps"
        );
    }

    #[test]
    fn the_door_is_out_of_the_local_minus_z_side() {
        let hut = |facing| {
            Building::new(
                BuildingKind::Hut { size: 1 },
                TribeId::Blue,
                20 * 512,
                20 * 512,
                facing,
            )
        };
        let (cx, cz) = hut(0).centre();
        assert_eq!(hut(0).door(), (cx, cz - 600 - DOOR_GAP as u16));
        assert_eq!(
            hut(2).door(),
            (cx - 600 - DOOR_GAP as u16, cz),
            "a quarter turn takes -z to -x"
        );
        assert!(!hut(0).covers(hut(0).door(), 0) && hut(0).covers(hut(0).door(), DOOR_GAP));
        assert!(!hut(0).covers(hut(0).pile_point(7), 0));
    }

    #[test]
    fn centre_is_off_the_stored_corner() {
        let at = |kind, x, z| Building::new(kind, TribeId::Blue, x, z, 2).centre();
        assert_eq!(
            at(BuildingKind::Hut { size: 3 }, 0x0a00, 0x1400),
            (0x0b00, 0x1500)
        );
        assert_eq!(
            at(BuildingKind::DrumTower, 0x0a00, 0x1400),
            (0x0b00, 0x1500)
        );
        assert_eq!(
            at(BuildingKind::SpyTraining, 0x0a00, 0x1400),
            (0x0c00, 0x1600)
        );
        assert_eq!(at(BuildingKind::Vault, 0xfe00, 0), (0xff00, 0x0100));
        assert_eq!(at(BuildingKind::SpyTraining, 0xfe00, 0).0, 0, "wraps");
    }

    #[test]
    fn flatten_levels_around_the_centre() {
        let mut t = crate::terrain::Heightmap::new(128);
        for z in 0..128 {
            for x in 0..128 {
                t.set(x, z, 100 + (x * 7 + z * 13) as u16 % 50);
            }
        }
        Building::new(
            BuildingKind::Hut { size: 1 },
            TribeId::Blue,
            20 * 512,
            30 * 512,
            0,
        )
        .flatten(&mut t);
        let h = t.get(20, 30);
        for (x, z) in [(21, 30), (20, 31), (21, 31)] {
            assert_eq!(t.get(x, z), h, "the cell at the corner, centred");
        }
        assert_ne!(t.get(19, 29), h, "not centred on the corner");
    }
}
