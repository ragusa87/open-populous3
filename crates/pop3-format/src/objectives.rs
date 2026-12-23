//! The campaign's bonus objectives (rev/levels.md "Campaign bonus objectives" [exe]): `levels/levlspc2.dat`, a
//! 64-byte head (the new campaign's spells, buildings and vehicles masks) then one 24-byte record per campaign slot
//! (three objective slots and the slot's level number), and `levels/objectiv.dat`, 48 rows of four dwords.

use std::fmt;

pub const SPEC_SIZE: usize = 924;
pub const OBJECTIVES_SIZE: usize = 768;
pub const SLOTS: usize = 30;
pub const ROWS: usize = 48;
const HEAD: usize = 64;
const RECORD: usize = 24;
const LEVEL_IN_RECORD: usize = 12;
const ROW: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BadSize {
    pub expected: usize,
    pub found: usize,
}

impl fmt::Display for BadSize {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "expected {} bytes, found {}", self.expected, self.found)
    }
}

impl std::error::Error for BadSize {}

fn sized(data: &[u8], expected: usize) -> Result<(), BadSize> {
    (data.len() == expected).then_some(()).ok_or(BadSize {
        expected,
        found: data.len(),
    })
}

fn u32_at(data: &[u8], o: usize) -> u32 {
    u32::from_le_bytes(data[o..o + 4].try_into().expect("4 bytes"))
}

/// One objective slot of a level: the `objectiv.dat` row it tests and its reward (kind 1 a spell, 2 a building,
/// 3 a vehicle, as the bit of that mask; kind 0: the slot is unused).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ObjectiveSlot {
    pub row: u8,
    pub reward_kind: u8,
    pub reward_bit: u8,
}

/// A campaign slot's record: its three objective slots and its level number.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SlotSpec {
    pub objectives: [ObjectiveSlot; 3],
    pub level: u8,
}

/// `levlspc2.dat`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CampaignSpec {
    /// A new campaign's masks: learned spells, buildings, vehicles (head dwords 0 and 1, word at 0x34).
    pub spells: u32,
    pub buildings: u32,
    pub vehicles: u16,
    pub slots: Vec<SlotSpec>,
}

impl CampaignSpec {
    pub fn parse(data: &[u8]) -> Result<Self, BadSize> {
        sized(data, SPEC_SIZE)?;
        let slots = (0..SLOTS)
            .map(|s| {
                let r = HEAD + RECORD * s;
                SlotSpec {
                    objectives: std::array::from_fn(|i| ObjectiveSlot {
                        row: data[r + 4 * i],
                        reward_kind: data[r + 4 * i + 1],
                        reward_bit: data[r + 4 * i + 2],
                    }),
                    level: data[r + LEVEL_IN_RECORD],
                }
            })
            .collect();
        Ok(CampaignSpec {
            spells: u32_at(data, 0),
            buildings: u32_at(data, 4),
            vehicles: u16::from_le_bytes([data[0x34], data[0x35]]),
            slots,
        })
    }

    /// The record of campaign level `level`.
    pub fn slot_of(&self, level: u8) -> Option<&SlotSpec> {
        self.slots.iter().find(|s| s.level == level)
    }
}

/// An `objectiv.dat` row: its kind and parameters a, b, c.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ObjectiveRow {
    pub kind: u32,
    pub a: u32,
    pub b: u32,
    pub c: u32,
}

/// `objectiv.dat`'s rows.
pub fn parse_objectives(data: &[u8]) -> Result<Vec<ObjectiveRow>, BadSize> {
    sized(data, OBJECTIVES_SIZE)?;
    Ok((0..ROWS)
        .map(|r| {
            let o = ROW * r;
            ObjectiveRow {
                kind: u32_at(data, o),
                a: u32_at(data, o + 4),
                b: u32_at(data, o + 8),
                c: u32_at(data, o + 12),
            }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_spec_s_head_masks_and_slot_records() {
        let mut d = vec![0u8; SPEC_SIZE];
        d[0..4].copy_from_slice(&0x24u32.to_le_bytes());
        d[4..8].copy_from_slice(&0x2u32.to_le_bytes());
        d[0x34] = 6;
        let r = HEAD + RECORD * 3;
        d[r..r + 3].copy_from_slice(&[7, 1, 5]);
        d[r + 8..r + 11].copy_from_slice(&[9, 2, 4]);
        d[r + LEVEL_IN_RECORD] = 4;
        let spec = CampaignSpec::parse(&d).unwrap();
        assert_eq!((spec.spells, spec.buildings, spec.vehicles), (0x24, 2, 6));
        let slot = spec.slot_of(4).unwrap();
        assert_eq!(
            slot.objectives[0],
            ObjectiveSlot {
                row: 7,
                reward_kind: 1,
                reward_bit: 5
            }
        );
        assert_eq!(slot.objectives[1].reward_kind, 0, "unused");
        assert_eq!(slot.objectives[2].row, 9);
        assert!(CampaignSpec::parse(&d[..10]).is_err());
    }

    #[test]
    fn objective_rows_are_four_dwords() {
        let mut d = vec![0u8; OBJECTIVES_SIZE];
        d[16..20].copy_from_slice(&3u32.to_le_bytes());
        d[20..24].copy_from_slice(&25u32.to_le_bytes());
        let rows = parse_objectives(&d).unwrap();
        assert_eq!(rows.len(), ROWS);
        assert_eq!(
            rows[1],
            ObjectiveRow {
                kind: 3,
                a: 25,
                b: 0,
                c: 0
            }
        );
    }
}
