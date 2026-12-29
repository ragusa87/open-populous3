//! Game-balance numbers (docs/specs/huts-and-training.md "Balance and game turns"): plain data, grouped by
//! topic, read from `GameMap` instead of scattered module constants - one place to tune, and one place to
//! fill from a real install's `constant.dat` (`Balance::apply_constants`, reconciled one group at a time,
//! docs/todo/ai.md "Computer players (AI)" - the way `game_core::spell_book::SpellStats` already was). Lockstep
//! peers must agree on it: part of the game setup, not a global.

use crate::building::BuildingKind;
use crate::time::Every;
use crate::unit::UnitKind;
use crate::vehicle::VehicleKind;

/// A duration in the original's own game turns, as `constant.dat` stores it (rev/turn.md "Turns and
/// timing": the original runs 12 turns a second, same as our own ticks). `Balance::ticks` is the identity
/// today - a seam for a correction, not a guessed ratio, if a session that actually dumps `constant.dat` finds
/// its own encoding does not match ticks one for one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Turns(pub u32);

impl Turns {
    pub const fn new(n: u32) -> Turns {
        Turns(n)
    }
}

/// Houses: breeding and growth (huts-and-training.md "Huts" rules 5-6, rev/buildings.md "Huts: breeding and
/// growth").
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Huts {
    /// Breeding's own rhythm and step (`BREED_EVERY`, `BREED_STEP` [exe]).
    pub breed_every: Every,
    pub breed_step: u16,
    /// Growth's own rhythm, step and target (`GROW_EVERY`, `GROW_STEP` [exe]; `GROW_TARGET`, exe-only, no
    /// `constant.dat` entry [exe]).
    pub grow_every: Every,
    pub grow_step: u16,
    pub grow_target: u16,
    /// `HUT1..3_SPROG_TIME` by level (1-3) [files].
    pub sprog_time: [u16; 3],
    /// `SPROG%_POP_BAND_<lo>_<hi>%` by population band (`00_04` .. `95_99`) [files].
    pub sprog_pct: [u32; SPROG_BANDS],
    /// A freshly completed hut's own breed head start: not quite full, "the first brave comes quickly" [exe].
    pub fresh_breed_head_start: u16,
}

/// Population bands of breeding's `SPROG%` table.
pub const SPROG_BANDS: usize = 20;

/// The `constant.dat` name of `SPROG%` band `band`: a 5 % share of 200 people each, `00_04` for band 0.
pub fn sprog_key(band: usize) -> String {
    format!("SPROG%_POP_BAND_{:02}_{:02}%", band * 5, band * 5 + 4)
}

/// The `constant.dat` name of the training band ending at `bound` specialists: `TRAIN_MANA_BAND_00_03` for 3, the band
/// starting one past the previous bound (4 apart, the last 16-20).
pub fn train_band_key(bound: usize) -> String {
    let from = match bound {
        20 => 16,
        b => b.saturating_sub(3),
    };
    format!("TRAIN_MANA_BAND_{from:02}_{bound:02}")
}

/// Training huts (huts-and-training.md "Training huts", rev/buildings.md "Training buildings").
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Training {
    /// The cost is recomputed on this rhythm while training ("Cost" [exe]).
    pub recost_every: Every,
    /// Turns before the next is let in after one went in, and after one came out ("The queue at the door"
    /// [exe]).
    pub admit_gap: Turns,
    pub left_gap: Turns,
    /// Percent of the cost by the number of that kind the tribe already has, up to each bound
    /// (`TRAIN_MANA_BAND_*`); above the last, `top_band`.
    pub bands: [(usize, u32); 5],
    pub top_band: u32,
    /// Mana to train one (`HUMAN_TRAIN_MANA_WARR`/`_PREACH`/`_SPY`/`_SWARR`; the computer players' 1000 once
    /// tribes have a controller, `headcount::mana_income`'s own gap).
    pub warrior_mana: u32,
    pub preacher_mana: u32,
    pub spy_mana: u32,
    pub firewarrior_mana: u32,
    /// A computer player's (`CP_TRAIN_MANA_WARR`/`_PREACH`/`_SPY`/`_SWARR`).
    pub computer_warrior_mana: u32,
    pub computer_preacher_mana: u32,
    pub computer_spy_mana: u32,
    pub computer_firewarrior_mana: u32,
}

/// Mana income (huts-and-training.md "Huts" rule 7, rev/economy.md "Income").
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Income {
    /// The income's rhythm: every 4 turns, the exe's own mask 3 (rev/economy.md "Income", measured);
    /// `constant.dat`'s `MANA_UPDATE_FREQ` never reaches it.
    pub update_every: Every,
    /// `HUMAN_MANA_ADJUST` (a fraction, ×1.25 default; the file's percent over 100): always used today, no AI/controller type exists yet
    /// to pick `COMPUTER_MANA_ADJUST` instead.
    pub human_adjust_num: u32,
    pub human_adjust_den: u32,
    /// `COMPUTER_MANA_ADJUST`, a computer player's.
    pub computer_adjust_num: u32,
    pub computer_adjust_den: u32,
    /// Mana per busy/idle person (`MANA_BUSY_BRAVES`/`_IDLE_BRAVES`, `_BUSY_SPECIALS`/`_IDLE_SPECIALS`,
    /// `_F_SHAMEN`): the shaman's own rate applies whether she is busy or not.
    pub brave_busy: u32,
    pub brave_idle: u32,
    pub specialist_busy: u32,
    pub specialist_idle: u32,
    pub shaman: u32,
}

/// A drum tower's detection radius by its occupant's kind, in cells (`<TYPE>_DT_RADIUS`, constants.md "Units";
/// rev/ui.md "Watchtower sentry scan and alarm": defaults 4 / 7 / 5 / 5 / 8 / 3 for brave, warrior,
/// preacher, spy, firewarrior, shaman, the real numbers as a range has no economy to protect). Read by the
/// planet view's tower discs so far; the sentry scan itself is not ours yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Detection {
    pub brave: u8,
    pub warrior: u8,
    pub preacher: u8,
    pub spy: u8,
    pub firewarrior: u8,
    pub shaman: u8,
}

impl Detection {
    /// `kind`'s radius in a tower; none for those who never man one (wildmen, the Angel of Death).
    pub fn radius(&self, kind: UnitKind) -> Option<u8> {
        match kind {
            UnitKind::Brave => Some(self.brave),
            UnitKind::Warrior => Some(self.warrior),
            UnitKind::Preacher => Some(self.preacher),
            UnitKind::Spy => Some(self.spy),
            UnitKind::Firewarrior => Some(self.firewarrior),
            UnitKind::Shaman => Some(self.shaman),
            UnitKind::Wildman | UnitKind::AngelOfDeath => None,
        }
    }

    /// The `constant.dat` key of each field, by the type names its `<TYPE>_SPEED` keys use.
    const KEYS: [&'static str; 6] = [
        "BRAVE",
        "WARRIOR",
        "RELIGIOUS",
        "SPY",
        "SUPER_WARRIOR",
        "MEDICINE_MAN",
    ];

    fn fields(&mut self) -> [&mut u8; 6] {
        [
            &mut self.brave,
            &mut self.warrior,
            &mut self.preacher,
            &mut self.spy,
            &mut self.firewarrior,
            &mut self.shaman,
        ]
    }
}

/// Per-kind life (hit points; `kind_stats.rs`'s own `KindStats::life`, constants.md "Units" `LIFE_<P>"):
/// our own defaults already are the traced real numbers, so this only matters for a modded install with
/// different ones. No entry for a wildman: no `LIFE_` constant names it, its 32 is the exe's own table
/// (rev/people.md "Starting and maximum life"), `KindStats::life` whatever the file. The Angel of Death's is `LIFE_AOD`
/// (spells.md "Original balance"), 10 000 like the exe's own per-type table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Units {
    pub shaman: u16,
    pub brave: u16,
    pub warrior: u16,
    pub preacher: u16,
    pub spy: u16,
    pub firewarrior: u16,
    pub angel: u16,
}

impl Units {
    /// `life`'s value for `kind` (`GameMap::spawn`/`with_shamans`/`change_owner`'s own correction over
    /// `Unit::new`/`Unit::change_owner`'s static `KindStats::life` default).
    pub fn life(&self, kind: UnitKind) -> u16 {
        match kind {
            UnitKind::Shaman => self.shaman,
            UnitKind::Brave => self.brave,
            UnitKind::Wildman => UnitKind::Wildman.stats().life,
            UnitKind::Warrior => self.warrior,
            UnitKind::Preacher => self.preacher,
            UnitKind::Spy => self.spy,
            UnitKind::Firewarrior => self.firewarrior,
            UnitKind::AngelOfDeath => self.angel,
        }
    }
}

/// Walking speed by kind, world units per turn (`<TYPE>_SPEED`, constants.md "Units"; `UnitKind::default_speed`, our
/// placeholders). Copied onto each person as it is made (`Unit::speed`, as the original keeps it per person, rev/people.md
/// "Walking speed"). No entry for a wildman or the Angel: no constant names them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Speeds {
    pub shaman: i32,
    pub brave: i32,
    pub warrior: i32,
    pub preacher: i32,
    pub spy: i32,
    pub firewarrior: i32,
}

impl Speeds {
    pub fn of(&self, kind: UnitKind) -> i32 {
        match kind {
            UnitKind::Shaman => self.shaman,
            UnitKind::Brave => self.brave,
            UnitKind::Warrior => self.warrior,
            UnitKind::Preacher => self.preacher,
            UnitKind::Spy => self.spy,
            UnitKind::Firewarrior => self.firewarrior,
            UnitKind::Wildman | UnitKind::AngelOfDeath => kind.default_speed(),
        }
    }

    const fn defaults() -> Speeds {
        Speeds {
            shaman: UnitKind::Shaman.default_speed(),
            brave: UnitKind::Brave.default_speed(),
            warrior: UnitKind::Warrior.default_speed(),
            preacher: UnitKind::Preacher.default_speed(),
            spy: UnitKind::Spy.default_speed(),
            firewarrior: UnitKind::Firewarrior.default_speed(),
        }
    }

    fn fields(&mut self) -> [&mut i32; 6] {
        [
            &mut self.brave,
            &mut self.warrior,
            &mut self.preacher,
            &mut self.spy,
            &mut self.firewarrior,
            &mut self.shaman,
        ]
    }
}

/// Wood in pieces (`WOOD_<BUILDING>`, `WOOD_VEHICLE_*` over `WOOD_PIECE`, constants.md "Wood"; our defaults
/// `BuildingKind::default_wood_cost`, `VehicleKind::default_wood_cost`). Copied onto each building as it is added
/// (`Building::cost`). A kind our defaults make of no wood (the reconversion centre, scenery) stays so whatever the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Wood {
    pub hut: [u8; 3],
    pub drum_tower: u8,
    pub temple: u8,
    pub spy_training: u8,
    pub warrior_training: u8,
    pub firewarrior_training: u8,
    pub boat_hut: u8,
    pub airship_hut: u8,
    pub boat: u8,
    pub balloon: u8,
}

/// The file's wood amount of one piece (`WOOD_BRAVE`, a brave's load).
pub const WOOD_PIECE: u32 = 100;

impl Wood {
    pub fn building(&self, kind: BuildingKind) -> u8 {
        match kind {
            BuildingKind::Hut { size } => self.hut[(size.clamp(1, 3) - 1) as usize],
            BuildingKind::DrumTower => self.drum_tower,
            BuildingKind::Temple => self.temple,
            BuildingKind::SpyTraining => self.spy_training,
            BuildingKind::WarriorTraining => self.warrior_training,
            BuildingKind::FirewarriorTraining => self.firewarrior_training,
            BuildingKind::BoatHut => self.boat_hut,
            BuildingKind::AirshipHut => self.airship_hut,
            other => other.default_wood_cost(),
        }
    }

    pub fn vehicle(&self, kind: VehicleKind) -> u8 {
        match kind {
            VehicleKind::Boat => self.boat,
            VehicleKind::Balloon => self.balloon,
        }
    }

    const fn defaults() -> Wood {
        Wood {
            hut: [
                BuildingKind::Hut { size: 1 }.default_wood_cost(),
                BuildingKind::Hut { size: 2 }.default_wood_cost(),
                BuildingKind::Hut { size: 3 }.default_wood_cost(),
            ],
            drum_tower: BuildingKind::DrumTower.default_wood_cost(),
            temple: BuildingKind::Temple.default_wood_cost(),
            spy_training: BuildingKind::SpyTraining.default_wood_cost(),
            warrior_training: BuildingKind::WarriorTraining.default_wood_cost(),
            firewarrior_training: BuildingKind::FirewarriorTraining.default_wood_cost(),
            boat_hut: BuildingKind::BoatHut.default_wood_cost(),
            airship_hut: BuildingKind::AirshipHut.default_wood_cost(),
            boat: VehicleKind::Boat.default_wood_cost(),
            balloon: VehicleKind::Balloon.default_wood_cost(),
        }
    }

    fn apply_constants(&mut self, raw: &pop3_format::Constants) {
        let [h1, h2, h3] = &mut self.hut;
        for (key, pieces) in [
            ("WOOD_HUT_1", h1),
            ("WOOD_HUT_2", h2),
            ("WOOD_HUT_3", h3),
            ("WOOD_DRUM_TOWER", &mut self.drum_tower),
            ("WOOD_TEMPLE", &mut self.temple),
            ("WOOD_SPY_HUT", &mut self.spy_training),
            ("WOOD_WARRIOR", &mut self.warrior_training),
            ("WOOD_SUPER", &mut self.firewarrior_training),
            ("WOOD_BOAT_1", &mut self.boat_hut),
            ("WOOD_AIR_1", &mut self.airship_hut),
            ("WOOD_VEHICLE_BOAT1", &mut self.boat),
            ("WOOD_VEHICLE_AIRSHIP_1", &mut self.balloon),
        ] {
            if let Some(v) = raw.get(key).map(|v| v / WOOD_PIECE).filter(|&v| v > 0) {
                *pieces = v.min(u8::MAX as u32) as u8;
            }
        }
    }
}

/// The trees' wood, by the scenery model they come from (1-6; the generated maps' other types take one of these in
/// turn): our defaults are the original's own numbers, how fast wood comes back being no economy of ours.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Trees {
    /// Pieces a full tree gives (`TREE<N>_WOOD_VALUE` over `WOOD_PIECE`).
    full: [u8; 6],
    /// Wood regained every 16 turns, out of `WOOD_PIECE` a piece (`TREE<N>_WOOD_GROW`).
    grow: [u16; 6],
}

impl Default for Trees {
    fn default() -> Trees {
        Trees::defaults()
    }
}

impl Trees {
    const fn defaults() -> Trees {
        Trees {
            full: [crate::tree::MAX_SIZE; 6],
            grow: [crate::tree::WOOD_GROW; 6],
        }
    }

    pub fn full(&self, variant: u8) -> u8 {
        self.full[variant as usize % self.full.len()]
    }

    pub fn grow(&self, variant: u8) -> u16 {
        self.grow[variant as usize % self.grow.len()]
    }

    fn apply_constants(&mut self, raw: &pop3_format::Constants) {
        for (k, (full, grow)) in self.full.iter_mut().zip(&mut self.grow).enumerate() {
            let read = |what: &str| raw.get(&format!("TREE{}_WOOD_{what}", k + 1));
            if let Some(v) = read("VALUE").map(|v| v / WOOD_PIECE).filter(|&v| v > 0) {
                *full = v.min(u8::MAX as u32) as u8;
            }
            if let Some(v) = read("GROW") {
                *grow = v.min(WOOD_PIECE) as u16;
            }
        }
    }
}

/// A blow's strength at full life by kind (`FIGHT_DAMAGE_<P>`, constants.md "Units"; `KindStats::fight_damage`, our
/// defaults already the real numbers). No entry for a wildman or the Angel: they never fight in a melee.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FightDamage {
    pub shaman: u16,
    pub brave: u16,
    pub warrior: u16,
    pub preacher: u16,
    pub spy: u16,
    pub firewarrior: u16,
}

impl FightDamage {
    pub fn of(&self, kind: UnitKind) -> u16 {
        match kind {
            UnitKind::Shaman => self.shaman,
            UnitKind::Brave => self.brave,
            UnitKind::Warrior => self.warrior,
            UnitKind::Preacher => self.preacher,
            UnitKind::Spy => self.spy,
            UnitKind::Firewarrior => self.firewarrior,
            UnitKind::Wildman | UnitKind::AngelOfDeath => kind.stats().fight_damage,
        }
    }

    const fn from_stats() -> FightDamage {
        FightDamage {
            shaman: UnitKind::Shaman.stats().fight_damage,
            brave: UnitKind::Brave.stats().fight_damage,
            warrior: UnitKind::Warrior.stats().fight_damage,
            preacher: UnitKind::Preacher.stats().fight_damage,
            spy: UnitKind::Spy.stats().fight_damage,
            firewarrior: UnitKind::Firewarrior.stats().fight_damage,
        }
    }
}

/// The Angel of Death's own end (spells.md "Original balance"): it dies once it has lived `duration` or made
/// `kill_count` kills, whichever comes first (angel_of_death.rs). Timings and counts, so the real numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Angels {
    /// `AOD_DURATION`.
    pub duration: Turns,
    /// `AOD_KILL_COUNT`.
    pub kill_count: u8,
}

/// Spies (docs/specs/units.md "Spies").
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Spies {
    /// `SPY_DISGUISE_DELAY`: turns a fresh disguise takes to settle (`disguise.rs`).
    pub disguise_delay: Turns,
}

/// Sermons (docs/specs/combat.md "Sermon", rev/preach.md "Preacher conversion"). A timing and a chance,
/// so the real numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Sermons {
    /// `PREACHEE_CONV_FREQ`: turns between two conversion rolls, half of it before the first (but the tutorial's).
    pub conv_freq: Turns,
    /// `PREACHEE_CONV_CHANCE`: a roll converts one time in this many.
    pub conv_chance: u32,
}

/// Every game-balance number, grouped by topic (huts-and-training.md "Balance and game turns").
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Balance {
    pub huts: Huts,
    pub training: Training,
    pub income: Income,
    pub units: Units,
    pub fight_damage: FightDamage,
    pub speeds: Speeds,
    pub wood: Wood,
    #[serde(default)]
    pub trees: Trees,
    pub spies: Spies,
    pub angels: Angels,
    pub detection: Detection,
    pub sermons: Sermons,
}

impl Balance {
    /// Our own defaults: the original's own values (rev/README.md, constants.md), written by hand, used
    /// in generated mode and the sandboxes - to tune later. `Balance::from_constants` will fill one from
    /// `constant.dat` instead, once `pop3_format::constants` exists, when an install is present.
    pub const fn ours() -> Balance {
        Balance {
            huts: Huts {
                breed_every: Every::new(4),
                breed_step: 2,
                grow_every: Every::new(16),
                grow_step: 8,
                grow_target: 2400,
                sprog_time: [4000, 3000, 2000],
                sprog_pct: [
                    30, 35, 40, 50, 60, 70, 80, 90, 100, 110, 120, 130, 140, 150, 160, 170, 180,
                    190, 195, 200,
                ],
                fresh_breed_head_start: 54,
            },
            training: Training {
                recost_every: Every::new(16),
                admit_gap: Turns::new(16),
                left_gap: Turns::new(12),
                bands: [(3, 100), (7, 125), (11, 150), (15, 175), (20, 200)],
                top_band: 250,
                warrior_mana: 3500,
                preacher_mana: 3500,
                spy_mana: 4000,
                firewarrior_mana: 4000,
                computer_warrior_mana: 1000,
                computer_preacher_mana: 1000,
                computer_spy_mana: 1000,
                computer_firewarrior_mana: 1000,
            },
            income: Income {
                update_every: Every::new(4),
                human_adjust_num: 5,
                human_adjust_den: 4,
                computer_adjust_num: 1,
                computer_adjust_den: 2,
                brave_busy: 15,
                brave_idle: 4,
                specialist_busy: 5,
                specialist_idle: 4,
                shaman: 30,
            },
            units: Units {
                shaman: 2000,
                brave: 1000,
                warrior: 1800,
                preacher: 1100,
                spy: 600,
                firewarrior: 700,
                angel: 10_000,
            },
            fight_damage: FightDamage::from_stats(),
            speeds: Speeds::defaults(),
            wood: Wood::defaults(),
            trees: Trees::defaults(),
            spies: Spies {
                disguise_delay: Turns::new(crate::disguise::DISGUISE_DELAY.get()),
            },
            angels: Angels {
                duration: Turns::new(2500),
                kill_count: 40,
            },
            detection: Detection {
                brave: 4,
                warrior: 7,
                preacher: 5,
                spy: 5,
                firewarrior: 8,
                shaman: 3,
            },
            sermons: Sermons {
                conv_freq: Turns::new(200),
                conv_chance: 3,
            },
        }
    }

    /// `t` as ticks: identity today, see `Turns`.
    pub fn ticks(self, t: Turns) -> u32 {
        t.0
    }

    /// Corrects each group `constant.dat` actually backs, one at a time (docs/todo/ai.md "Computer players (AI)"):
    /// `units.life` (`LIFE_<P>`), `spies`, `angels`, the huts' breeding times and bands, the training costs and
    /// top band, and the income's rhythm, human adjustment and shaman rate so far, the way `SpellBook::apply_constants` already does for spells.
    /// A missing or unreadable key leaves that kind's own default untouched, same lenient spirit.
    /// The per-kind suffixes are the file's own (`LIFE_SHAMEN`, `_WARR`, `_PREACH`, `_SWARR`, constants.md "Units").
    pub fn apply_constants(&mut self, raw: &pop3_format::Constants) {
        let u = &mut self.units;
        for (key, life) in [
            ("LIFE_SHAMEN", &mut u.shaman),
            ("LIFE_BRAVE", &mut u.brave),
            ("LIFE_WARR", &mut u.warrior),
            ("LIFE_PREACH", &mut u.preacher),
            ("LIFE_SPY", &mut u.spy),
            ("LIFE_SWARR", &mut u.firewarrior),
        ] {
            if let Some(v) = raw.get(key) {
                *life = v.min(u16::MAX as u32) as u16;
            }
        }
        let d = &mut self.fight_damage;
        for (key, damage) in [
            ("FIGHT_DAMAGE_SHAMAN", &mut d.shaman),
            ("FIGHT_DAMAGE_BRAVE", &mut d.brave),
            ("FIGHT_DAMAGE_WARR", &mut d.warrior),
            ("FIGHT_DAMAGE_PREACH", &mut d.preacher),
            ("FIGHT_DAMAGE_SPY", &mut d.spy),
            ("FIGHT_DAMAGE_SWARR", &mut d.firewarrior),
        ] {
            if let Some(v) = raw.get(key) {
                *damage = v.min(u16::MAX as u32) as u16;
            }
        }
        if let Some(v) = raw.get("LIFE_AOD") {
            u.angel = v as u16;
        }
        if let Some(v) = raw.get("SPY_DISGUISE_DELAY") {
            self.spies.disguise_delay = Turns::new(v);
        }
        if let Some(v) = raw.get("AOD_DURATION") {
            self.angels.duration = Turns::new(v);
        }
        if let Some(v) = raw.get("AOD_KILL_COUNT") {
            self.angels.kill_count = v.min(u8::MAX as u32) as u8;
        }
        if let Some(v) = raw.get("PREACHEE_CONV_FREQ").filter(|&v| v > 0) {
            self.sermons.conv_freq = Turns::new(v);
        }
        if let Some(v) = raw.get("PREACHEE_CONV_CHANCE").filter(|&v| v > 0) {
            self.sermons.conv_chance = v;
        }
        for (key, speed) in Detection::KEYS.iter().zip(self.speeds.fields()) {
            if let Some(v) = raw.get(&format!("{key}_SPEED")).filter(|&v| v > 0) {
                *speed = v.min(i32::MAX as u32) as i32;
            }
        }
        self.wood.apply_constants(raw);
        self.trees.apply_constants(raw);
        for (key, radius) in Detection::KEYS.iter().zip(self.detection.fields()) {
            if let Some(v) = raw.get(&format!("{key}_DT_RADIUS")) {
                *radius = v.min(u8::MAX as u32) as u8;
            }
        }
        self.apply_economy(raw);
    }

    /// The huts, training and income keys of `apply_constants`.
    fn apply_economy(&mut self, raw: &pop3_format::Constants) {
        for (level, time) in self.huts.sprog_time.iter_mut().enumerate() {
            if let Some(v) = raw.get(&format!("HUT{}_SPROG_TIME", level + 1)) {
                *time = v.min(u16::MAX as u32) as u16;
            }
        }
        for (band, pct) in self.huts.sprog_pct.iter_mut().enumerate() {
            if let Some(v) = raw.get(&sprog_key(band)) {
                *pct = v;
            }
        }
        let t = &mut self.training;
        for (key, mana) in [
            ("HUMAN_TRAIN_MANA_WARR", &mut t.warrior_mana),
            ("HUMAN_TRAIN_MANA_PREACH", &mut t.preacher_mana),
            ("HUMAN_TRAIN_MANA_SPY", &mut t.spy_mana),
            ("HUMAN_TRAIN_MANA_SWARR", &mut t.firewarrior_mana),
            ("CP_TRAIN_MANA_WARR", &mut t.computer_warrior_mana),
            ("CP_TRAIN_MANA_PREACH", &mut t.computer_preacher_mana),
            ("CP_TRAIN_MANA_SPY", &mut t.computer_spy_mana),
            ("CP_TRAIN_MANA_SWARR", &mut t.computer_firewarrior_mana),
        ] {
            if let Some(v) = raw.get(key) {
                *mana = v;
            }
        }
        for (bound, pct) in t.bands.iter_mut() {
            if let Some(v) = raw.get(&train_band_key(*bound)) {
                *pct = v;
            }
        }
        if let Some(v) = raw.get("TRAIN_MANA_BAND_21+") {
            t.top_band = v;
        }
        let i = &mut self.income;
        if let Some(v) = raw.get("HUMAN_MANA_ADJUST") {
            (i.human_adjust_num, i.human_adjust_den) = (v, 100);
        }
        if let Some(v) = raw.get("COMPUTER_MANA_ADJUST") {
            (i.computer_adjust_num, i.computer_adjust_den) = (v, 100);
        }
        if let Some(v) = raw.get("MANA_F_SHAMEN") {
            i.shaman = v;
        }
    }
}

impl Default for Balance {
    fn default() -> Balance {
        Balance::ours()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turns_are_ticks_today() {
        assert_eq!(Balance::ours().ticks(Turns::new(16)), 16);
    }

    #[test]
    fn a_wildman_s_life_is_its_own_32() {
        assert_eq!(Balance::ours().units.life(UnitKind::Wildman), 32);
    }

    #[test]
    fn the_angels_own_life_defaults_to_its_kind_stats() {
        assert_eq!(
            Balance::ours().units.life(UnitKind::AngelOfDeath),
            UnitKind::AngelOfDeath.stats().life
        );
    }

    #[test]
    fn apply_constants_reads_the_angels_own_life_lifetime_and_kill_count() {
        let mut balance = Balance::ours();
        let raw = pop3_format::Constants::parse(
            b"P3CONST_LIFE_AOD = 900\nP3CONST_AOD_DURATION = 77\nP3CONST_AOD_KILL_COUNT = 3\n",
        )
        .unwrap();
        balance.apply_constants(&raw);
        assert_eq!(balance.units.life(UnitKind::AngelOfDeath), 900);
        assert_eq!(
            balance.angels,
            Angels {
                duration: Turns::new(77),
                kill_count: 3
            }
        );
    }

    #[test]
    fn apply_constants_reads_the_sermon_timing_and_chance() {
        let mut balance = Balance::ours();
        let raw = pop3_format::Constants::parse(
            b"P3CONST_PREACHEE_CONV_FREQ = 120\nP3CONST_PREACHEE_CONV_CHANCE = 0\n",
        )
        .unwrap();
        balance.apply_constants(&raw);
        assert_eq!(
            balance.sermons,
            Sermons {
                conv_freq: Turns::new(120),
                conv_chance: 3
            },
            "a zero chance is ignored"
        );
    }

    #[test]
    fn apply_constants_reads_life_by_the_files_own_suffixes() {
        let mut balance = Balance::ours();
        let raw = pop3_format::Constants::parse(
            b"P3CONST_LIFE_SHAMEN = 2100\nP3CONST_LIFE_WARR = 1900\nP3CONST_LIFE_PREACH = 1200\nP3CONST_LIFE_SWARR = 800\n",
        )
        .unwrap();
        balance.apply_constants(&raw);
        let u = balance.units;
        assert_eq!(
            (u.shaman, u.warrior, u.preacher, u.firewarrior),
            (2100, 1900, 1200, 800)
        );
    }

    #[test]
    fn apply_constants_reads_fight_damage_by_kind() {
        let mut balance = Balance::ours();
        assert_eq!(balance.fight_damage.of(UnitKind::Warrior), 360);
        balance.apply_constants(
            &pop3_format::Constants::parse(b"P3CONST_FIGHT_DAMAGE_WARR = 400\n").unwrap(),
        );
        assert_eq!(balance.fight_damage.of(UnitKind::Warrior), 400);
        assert_eq!(balance.fight_damage.of(UnitKind::Brave), 60);
    }

    #[test]
    fn apply_constants_reads_speeds_and_wood_falling_back_on_the_defaults() {
        let mut balance = Balance::ours();
        balance.apply_constants(
            &pop3_format::Constants::parse(
                b"P3CONST_WARRIOR_SPEED = 59\nP3CONST_MEDICINE_MAN_SPEED = 58\nP3CONST_WOOD_AIR_1 = 800\nP3CONST_WOOD_HUT_2 = 400\nP3CONST_WOOD_VEHICLE_BOAT1 = 600\nP3CONST_WOOD_TEMPLE = 0\n",
            )
            .unwrap(),
        );
        let (s, w) = (balance.speeds, balance.wood);
        assert_eq!((s.of(UnitKind::Warrior), s.of(UnitKind::Shaman)), (59, 58));
        assert_eq!(s.of(UnitKind::Brave), UnitKind::Brave.default_speed());
        assert_eq!(w.building(BuildingKind::AirshipHut), 8);
        assert_eq!(w.building(BuildingKind::Hut { size: 2 }), 4);
        assert_eq!(w.building(BuildingKind::Hut { size: 1 }), 3);
        assert_eq!(w.vehicle(VehicleKind::Boat), 6);
        assert_eq!(w.building(BuildingKind::Temple), 8, "a zero is ignored");
        assert_eq!(w.building(BuildingKind::Reconversion), 0);
    }

    #[test]
    fn apply_constants_reads_the_trees_by_model() {
        let mut balance = Balance::ours();
        let file = b"P3CONST_TREE2_WOOD_VALUE = 600\nP3CONST_TREE2_WOOD_GROW = 5\nP3CONST_TREE3_WOOD_VALUE = 0\nP3CONST_TREE3_WOOD_GROW = 0\n";
        balance.apply_constants(&pop3_format::Constants::parse(file).unwrap());
        let read = |variant| (balance.trees.full(variant), balance.trees.grow(variant));
        assert_eq!(read(0), (4, 2), "not in the file");
        assert_eq!((read(1), read(7)), ((6, 5), (6, 5)));
        assert_eq!(
            read(2),
            (4, 0),
            "no tree of nothing, one that never grows back"
        );
    }

    #[test]
    fn the_training_band_keys_and_percentages() {
        let keys: Vec<String> = Balance::ours()
            .training
            .bands
            .iter()
            .map(|&(b, _)| train_band_key(b))
            .collect();
        assert_eq!(
            keys,
            [
                "TRAIN_MANA_BAND_00_03",
                "TRAIN_MANA_BAND_04_07",
                "TRAIN_MANA_BAND_08_11",
                "TRAIN_MANA_BAND_12_15",
                "TRAIN_MANA_BAND_16_20"
            ]
        );
        let mut balance = Balance::ours();
        balance.apply_constants(
            &pop3_format::Constants::parse(b"P3CONST_TRAIN_MANA_BAND_08_11 = 140\n").unwrap(),
        );
        assert_eq!(balance.training.bands[2], (11, 140));
        assert_eq!(balance.training.bands[1], Balance::ours().training.bands[1]);
    }

    #[test]
    fn apply_constants_overrides_only_the_keys_a_file_actually_has() {
        let mut balance = Balance::ours();
        let raw = pop3_format::Constants::parse(b"P3CONST_LIFE_BRAVE = 4242\n").unwrap();
        balance.apply_constants(&raw);
        assert_eq!(balance.units.brave, 4242, "overridden by the file");
        assert_eq!(
            balance.units.warrior,
            Balance::ours().units.warrior,
            "no LIFE_WARR key: default kept"
        );
        assert_eq!(
            balance.units.life(UnitKind::Wildman),
            32,
            "no file line names it"
        );
    }

    #[test]
    fn apply_constants_reads_the_towers_detection_radii() {
        let mut balance = Balance::ours();
        assert_eq!(balance.detection.radius(UnitKind::Firewarrior), Some(8));
        let raw = pop3_format::Constants::parse(
            b"P3CONST_RELIGIOUS_DT_RADIUS = 9
P3CONST_SUPER_WARRIOR_DT_RADIUS = 2
",
        )
        .unwrap();
        balance.apply_constants(&raw);
        assert_eq!(balance.detection.radius(UnitKind::Preacher), Some(9));
        assert_eq!(balance.detection.radius(UnitKind::Firewarrior), Some(2));
        assert_eq!(
            balance.detection.radius(UnitKind::Warrior),
            Some(7),
            "no key: default kept"
        );
        assert_eq!(balance.detection.radius(UnitKind::Wildman), None);
    }

    #[test]
    fn the_sprog_keys_name_each_five_percent_share() {
        assert_eq!(sprog_key(0), "SPROG%_POP_BAND_00_04%");
        assert_eq!(sprog_key(SPROG_BANDS - 1), "SPROG%_POP_BAND_95_99%");
    }

    #[test]
    fn apply_constants_reads_the_huts_training_and_income_groups() {
        let mut balance = Balance::ours();
        let raw = pop3_format::Constants::parse(
            b"P3CONST_HUT2_SPROG_TIME = 2500\nP3CONST_SPROG%_POP_BAND_10_14% = 44\nP3CONST_HUMAN_TRAIN_MANA_SWARR = 4100\nP3CONST_HUMAN_TRAIN_MANA_PREACH = 3300\nP3CONST_TRAIN_MANA_BAND_21+ = 260\nP3CONST_MANA_UPDATE_FREQ = 31\nP3CONST_HUMAN_MANA_ADJUST = 150\nP3CONST_MANA_F_SHAMEN = 33\nP3CONST_CP_TRAIN_MANA_WARR = 900\nP3CONST_COMPUTER_MANA_ADJUST = 40\n",
        )
        .unwrap();
        balance.apply_constants(&raw);
        let ours = Balance::ours();
        assert_eq!(balance.huts.sprog_time, [4000, 2500, 2000]);
        assert_eq!(
            (balance.huts.sprog_pct[2], balance.huts.sprog_pct[3]),
            (44, ours.huts.sprog_pct[3])
        );
        let t = balance.training;
        assert_eq!(
            (
                t.warrior_mana,
                t.preacher_mana,
                t.spy_mana,
                t.firewarrior_mana,
                t.top_band
            ),
            (3500, 3300, 4000, 4100, 260)
        );
        assert_eq!(
            (t.computer_warrior_mana, t.computer_spy_mana),
            (900, ours.training.computer_spy_mana)
        );
        let i = balance.income;
        assert_eq!(
            (
                i.update_every,
                i.human_adjust_num,
                i.human_adjust_den,
                i.shaman
            ),
            (Every::new(4), 150, 100, 33)
        );
        assert_eq!((i.computer_adjust_num, i.computer_adjust_den), (40, 100));
    }

    #[test]
    fn mana_update_freq_never_reaches_the_income() {
        let mut balance = Balance::ours();
        balance.apply_constants(
            &pop3_format::Constants::parse(b"P3CONST_MANA_UPDATE_FREQ = 15\n").unwrap(),
        );
        assert_eq!(
            balance.income.update_every,
            Balance::ours().income.update_every
        );
    }
}
