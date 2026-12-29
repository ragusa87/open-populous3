//! The campaign header `save/SAVGAMnn.HDR` (slot 0 = the running campaign): which levels are won and reached.
//! See docs/specs/savegame.md "The original's campaign progress".

use crate::level::LevelError;
use std::path::{Path, PathBuf};

/// Every `SAVGAMnn.HDR`.
pub const FILE_SIZE: usize = 5016;
/// Level records, campaign level N in slot N-1.
pub const SLOTS: usize = 30;
const HEADER: usize = 88;
const RECORD: usize = 164;
const FLAGS_IN_RECORD: usize = 8;
const CURRENT: usize = 5014;

/// The running campaign's file in an install.
pub fn slot0_path(install: &Path) -> PathBuf {
    let dir = crate::install::subdir(install, "save");
    crate::find_file(&dir, "SAVGAM00.HDR").unwrap_or_else(|| dir.join("SAVGAM00.HDR"))
}

/// A level record's flags word; `WON`, `REACHED` and `MARKS` are written, the other bits are kept as read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LevelFlags(pub u16);

impl LevelFlags {
    pub const WON: u16 = 0x1;
    pub const SAVED: u16 = 0x2;
    pub const REACHED: u16 = 0x4;
    /// The player's people fought on the level, and its three bonus objectives met.
    pub const MARKS: u16 = 0x8 | 0xE00;

    pub fn won(self) -> bool {
        self.0 & Self::WON != 0
    }

    pub fn reached(self) -> bool {
        self.0 & Self::REACHED != 0
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Campaign {
    pub flags: [LevelFlags; SLOTS],
    /// 0-based slot of the level the campaign is on.
    pub current: u8,
}

fn flags_at(slot: usize) -> usize {
    HEADER + slot * RECORD + FLAGS_IN_RECORD
}

impl Campaign {
    pub fn parse(data: &[u8]) -> Result<Self, LevelError> {
        if data.len() != FILE_SIZE {
            return Err(LevelError::BadSize {
                expected: FILE_SIZE,
                got: data.len(),
            });
        }
        let mut flags = [LevelFlags::default(); SLOTS];
        for (slot, f) in flags.iter_mut().enumerate() {
            let at = flags_at(slot);
            *f = LevelFlags(u16::from_le_bytes([data[at], data[at + 1]]));
        }
        Ok(Campaign {
            flags,
            current: data[CURRENT],
        })
    }

    /// Writes the flags words and the current slot into an existing file's bytes, every other byte left as is.
    pub fn patch(&self, data: &mut [u8]) -> Result<(), LevelError> {
        if data.len() != FILE_SIZE {
            return Err(LevelError::BadSize {
                expected: FILE_SIZE,
                got: data.len(),
            });
        }
        for (slot, f) in self.flags.iter().enumerate() {
            let at = flags_at(slot);
            data[at..at + 2].copy_from_slice(&f.0.to_le_bytes());
        }
        data[CURRENT] = self.current;
        Ok(())
    }

    pub fn load(path: &Path) -> Result<Self, LevelError> {
        Self::parse(&std::fs::read(path)?)
    }

    /// Rewrites an existing file in place (never creates one).
    pub fn write_into(&self, path: &Path) -> Result<(), LevelError> {
        let mut data = std::fs::read(path)?;
        self.patch(&mut data)?;
        std::fs::write(path, data)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file() -> Vec<u8> {
        (0..FILE_SIZE).map(|i| (i * 7 % 251) as u8).collect()
    }

    #[test]
    fn reads_flags_at_their_record_offset() {
        let mut d = vec![0u8; FILE_SIZE];
        d[0x60..0x62].copy_from_slice(&0x209u16.to_le_bytes());
        d[0x60 + 4 * 0xA4] = 0x6;
        d[CURRENT] = 4;
        let c = Campaign::parse(&d).unwrap();
        assert!(c.flags[0].won() && !c.flags[0].reached());
        assert!(c.flags[4].reached() && !c.flags[4].won());
        assert_eq!(c.flags[1], LevelFlags(0));
        assert_eq!(c.current, 4);
    }

    #[test]
    fn patch_changes_only_flags_and_current() {
        let original = file();
        let mut c = Campaign::parse(&original).unwrap();
        c.flags[2] = LevelFlags(c.flags[2].0 | LevelFlags::WON);
        c.flags[3] = LevelFlags(LevelFlags::REACHED);
        c.current = 3;
        let mut d = original.clone();
        c.patch(&mut d).unwrap();
        assert_eq!(Campaign::parse(&d).unwrap(), c);
        let changed: Vec<usize> = (0..FILE_SIZE).filter(|&i| d[i] != original[i]).collect();
        let allowed =
            |i: usize| i == CURRENT || (0..SLOTS).any(|s| i == flags_at(s) || i == flags_at(s) + 1);
        assert!(
            !changed.is_empty() && changed.iter().all(|&i| allowed(i)),
            "{changed:?}"
        );
    }

    #[test]
    fn wrong_size_is_refused() {
        assert!(Campaign::parse(&[0; 100]).is_err());
        assert!(Campaign::default().patch(&mut [0; FILE_SIZE + 1]).is_err());
    }
}
