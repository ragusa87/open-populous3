//! A tribe's buildable kinds (the Build tab): which ones it may build, which it must discover first.
//! Construction itself comes later (docs/specs/buildings.md).

use crate::building::BuildingKind;
use pop3_format::level::{KIND_BUILDING, ThingData};
use pop3_format::{Level, LevelHeader};

/// The original panel's buildings, in its order: hut (placed at size 1), drum tower, temple, spy,
/// warrior and firewarrior training, boat hut, airship hut.
pub const BUILDABLE: [BuildingKind; 8] = [
    BuildingKind::Hut { size: 1 },
    BuildingKind::DrumTower,
    BuildingKind::Temple,
    BuildingKind::SpyTraining,
    BuildingKind::WarriorTraining,
    BuildingKind::FirewarriorTraining,
    BuildingKind::BoatHut,
    BuildingKind::AirshipHut,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BuildAvailability {
    /// Not in this level.
    Hidden,
    /// Shown as "?": its plans must be discovered first.
    Discoverable,
    Available,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BuildSlot {
    pub kind: BuildingKind,
    pub availability: BuildAvailability,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BuildBook {
    pub slots: Vec<BuildSlot>,
    /// Building one-shots held (a "once" discovery), each with the availability its kind goes back to once placed.
    #[serde(default)]
    once: Vec<(BuildingKind, BuildAvailability)>,
}

/// The panel kind a level model stands for: any hut size is the hut (built at size 1); others as is.
pub(crate) fn panel_kind(model: u8) -> Option<BuildingKind> {
    let kind = match BuildingKind::from_model(model) {
        BuildingKind::Hut { .. } => BuildingKind::Hut { size: 1 },
        k => k,
    };
    BUILDABLE.contains(&kind).then_some(kind)
}

/// The header models that make `kind` available: hut 1, the boat and airship huts' first model.
pub(crate) fn header_model(kind: BuildingKind) -> u8 {
    match kind {
        BuildingKind::Hut { .. } => 1,
        BuildingKind::DrumTower => 4,
        BuildingKind::Temple => 5,
        BuildingKind::SpyTraining => 6,
        BuildingKind::WarriorTraining => 7,
        BuildingKind::FirewarriorTraining => 8,
        BuildingKind::BoatHut => 13,
        BuildingKind::AirshipHut => 15,
        _ => 0,
    }
}

impl BuildBook {
    /// Every panel building, all with the same availability.
    pub fn all(availability: BuildAvailability) -> Self {
        BuildBook {
            slots: BUILDABLE
                .iter()
                .map(|&kind| BuildSlot { kind, availability })
                .collect(),
            once: Vec::new(),
        }
    }

    /// An original level's: the header's `BuildingsAvailable` kinds (bit N = model N) are
    /// available, the buildings of its discovery things (`DiscoveryType 2`) not yet available are "?".
    pub fn from_level(header: &LevelHeader, level: &Level) -> Self {
        Self::from_available(level, |m| header.building_available(m))
    }

    /// A computer tribe's, from its `cpatr` file's mask (bit N = model N) instead of the header's (rev/economy.md
    /// "Where each tribe's starting spell record comes from" [exe]).
    pub fn from_cpatr(attrs: &pop3_ai_script::cpatr::ComputerPlayerAttrs, level: &Level) -> Self {
        Self::from_available(level, |m| {
            attrs.starting_buildings.checked_shr(m as u32).unwrap_or(0) & 1 != 0
        })
    }

    fn from_available(level: &Level, available: impl Fn(u8) -> bool) -> Self {
        let mut book = BuildBook::all(BuildAvailability::Hidden);
        let discoveries = level.things.iter().filter_map(|t| match t.data() {
            ThingData::Discovery(d) if d.kind == KIND_BUILDING => panel_kind(d.model),
            _ => None,
        });
        for kind in discoveries {
            book.set(kind, BuildAvailability::Discoverable);
        }
        for kind in BUILDABLE {
            if available(header_model(kind)) {
                book.set(kind, BuildAvailability::Available);
            }
        }
        book
    }

    pub fn slot(&self, kind: BuildingKind) -> Option<&BuildSlot> {
        self.slots.iter().find(|s| s.kind == kind)
    }

    pub fn set(&mut self, kind: BuildingKind, availability: BuildAvailability) {
        if let Some(s) = self.slots.iter_mut().find(|s| s.kind == kind) {
            s.availability = availability;
        }
    }

    /// A building one-shot: `kind` can be placed once more (rev/ai.md "AI script opcodes: buckets, NAV_CHECK,
    /// one-shots, head triggers, flyby end").
    pub fn give_once(&mut self, kind: BuildingKind) {
        let Some(back) = self.slot(kind).map(|s| s.availability) else {
            return;
        };
        let back = self
            .once
            .iter()
            .find(|(k, _)| *k == kind)
            .map_or(back, |&(_, b)| b);
        self.once.push((kind, back));
        self.set(kind, BuildAvailability::Available);
    }

    /// Whether a one-shot of `kind` is held.
    pub fn holds_once(&self, kind: BuildingKind) -> bool {
        self.once.iter().any(|(k, _)| *k == kind)
    }

    /// A `kind` was placed: one of its one-shots is used up, its kind back to what it was once none is left.
    pub fn placed(&mut self, kind: BuildingKind) {
        let Some(i) = self.once.iter().position(|(k, _)| *k == kind) else {
            return;
        };
        let (_, back) = self.once.remove(i);
        if !self.holds_once(kind) {
            self.set(kind, back);
        }
    }

    /// The plans are found: "?" becomes available.
    pub fn discover(&mut self, kind: BuildingKind) {
        if self
            .slot(kind)
            .is_some_and(|s| s.availability == BuildAvailability::Discoverable)
        {
            self.set(kind, BuildAvailability::Available);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pop3_format::level::{DAT_SIZE, GENERAL_DISCOVERY, KIND_GENERAL, KIND_SPELL};

    fn header(models: &[u8]) -> LevelHeader {
        let mask = models.iter().fold(0xfffe_0001u32, |m, &b| m | 1 << b);
        let mut hdr = vec![0u8; 616];
        hdr[4..8].copy_from_slice(&mask.to_le_bytes());
        LevelHeader::parse(&hdr)
    }

    fn level(discoveries: &[(u8, u8)]) -> Level {
        let mut d = vec![0u8; DAT_SIZE];
        for (i, &(kind, model)) in discoveries.iter().enumerate() {
            let t = 81_987 + i * 55;
            d[t..t + 2].copy_from_slice(&[GENERAL_DISCOVERY, KIND_GENERAL]);
            d[t + 7..t + 10].copy_from_slice(&[kind, model, 1]);
        }
        Level::parse(&d).unwrap()
    }

    #[test]
    fn level_1_huts_and_the_warrior_hut_to_discover() {
        let book = BuildBook::from_level(
            &header(&[1, 2, 3, 18, 19]),
            &level(&[(KIND_BUILDING, 7), (KIND_SPELL, 7)]),
        );
        let avail = |k| book.slot(k).unwrap().availability;
        assert_eq!(
            avail(BuildingKind::Hut { size: 1 }),
            BuildAvailability::Available
        );
        assert_eq!(
            avail(BuildingKind::WarriorTraining),
            BuildAvailability::Discoverable
        );
        assert_eq!(
            avail(BuildingKind::Temple),
            BuildAvailability::Hidden,
            "a spell discovery of model 7 is not a building"
        );
        assert_eq!(
            book.slots.len(),
            BUILDABLE.len(),
            "vault and prison are never built"
        );
    }

    #[test]
    fn a_computer_builds_what_its_cpatr_mask_allows() {
        let mut file = vec![0u8; pop3_ai_script::cpatr::DAT_SIZE];
        file[84..88].copy_from_slice(&(1u32 << 1 | 1 << 7).to_le_bytes());
        let attrs = pop3_ai_script::cpatr::ComputerPlayerAttrs::parse(&file).unwrap();
        let book = BuildBook::from_cpatr(&attrs, &level(&[(KIND_BUILDING, 5)]));
        let avail = |k| book.slot(k).unwrap().availability;
        let hut = BuildingKind::Hut { size: 1 };
        assert_eq!(avail(hut), BuildAvailability::Available);
        assert_eq!(
            avail(BuildingKind::WarriorTraining),
            BuildAvailability::Available
        );
        assert_eq!(avail(BuildingKind::Temple), BuildAvailability::Discoverable);
        assert_eq!(avail(BuildingKind::DrumTower), BuildAvailability::Hidden);
    }

    #[test]
    fn boat_and_airship_huts_from_their_first_model() {
        let book = BuildBook::from_level(&header(&[13, 16]), &level(&[(KIND_BUILDING, 15)]));
        assert_eq!(
            book.slot(BuildingKind::BoatHut).unwrap().availability,
            BuildAvailability::Available
        );
        assert_eq!(
            book.slot(BuildingKind::AirshipHut).unwrap().availability,
            BuildAvailability::Discoverable
        );
    }

    #[test]
    fn a_building_one_shot_is_available_until_placed_then_back_to_what_it_was() {
        let mut book = BuildBook::all(BuildAvailability::Discoverable);
        book.give_once(BuildingKind::Temple);
        book.give_once(BuildingKind::Temple);
        assert!(book.holds_once(BuildingKind::Temple));
        assert_eq!(
            book.slot(BuildingKind::Temple).unwrap().availability,
            BuildAvailability::Available
        );
        book.placed(BuildingKind::Temple);
        assert!(book.holds_once(BuildingKind::Temple), "one left");
        book.placed(BuildingKind::Temple);
        assert!(!book.holds_once(BuildingKind::Temple));
        assert_eq!(
            book.slot(BuildingKind::Temple).unwrap().availability,
            BuildAvailability::Discoverable
        );
        book.placed(BuildingKind::Temple);
        assert_eq!(
            book.slot(BuildingKind::Temple).unwrap().availability,
            BuildAvailability::Discoverable,
            "nothing held, nothing changes"
        );
    }

    #[test]
    fn available_wins_over_a_discovery_and_discover_unlocks() {
        let mut book = BuildBook::from_level(
            &header(&[4]),
            &level(&[(KIND_BUILDING, 4), (KIND_BUILDING, 3), (KIND_BUILDING, 6)]),
        );
        assert_eq!(
            book.slot(BuildingKind::DrumTower).unwrap().availability,
            BuildAvailability::Available
        );
        assert_eq!(
            book.slot(BuildingKind::Hut { size: 1 })
                .unwrap()
                .availability,
            BuildAvailability::Discoverable,
            "any hut size"
        );
        book.discover(BuildingKind::SpyTraining);
        assert_eq!(
            book.slot(BuildingKind::SpyTraining).unwrap().availability,
            BuildAvailability::Available
        );
    }
}
