//! The front end's files (`data/fenew/`, docs/specs/rev/menus.md "Files and widget placement"): a background set
//! (640x480 image, palette, fade and blend tables), the menu fonts of a code page, the logo and its shadow by
//! language, the pointer, the cursor glow, the box tiles and the slider. Every `.spr` is a PSFB bank
//! (`SpriteBank`); lookups ignore case.

use crate::{LevelError, SpriteBank, find_file};
use std::path::Path;

pub const WIDTH: usize = 640;
pub const HEIGHT: usize = 480;
const FADE_LEVELS: usize = 64;

/// A font of the front end (index in the original's font table).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontRole {
    Small = 0,
    Idle20 = 1,
    Highlighted20 = 2,
    Label20 = 3,
    Title20 = 4,
    Shadow20 = 5,
    Idle33 = 6,
    Highlighted33 = 7,
    Label33 = 8,
    Title33 = 9,
    Shadow33 = 10,
}

impl FontRole {
    pub const ALL: [FontRole; 11] = [
        FontRole::Small,
        FontRole::Idle20,
        FontRole::Highlighted20,
        FontRole::Label20,
        FontRole::Title20,
        FontRole::Shadow20,
        FontRole::Idle33,
        FontRole::Highlighted33,
        FontRole::Label33,
        FontRole::Title33,
        FontRole::Shadow33,
    ];

    fn stem(self) -> &'static str {
        match self {
            FontRole::Small => "feft15",
            FontRole::Idle20 => "feft20",
            FontRole::Highlighted20 => "fehi20",
            FontRole::Label20 => "felo20",
            FontRole::Title20 => "feti20",
            FontRole::Shadow20 => "fesd20",
            FontRole::Idle33 => "feft33",
            FontRole::Highlighted33 => "fehi33",
            FontRole::Label33 => "felo33",
            FontRole::Title33 => "feti33",
            FontRole::Shadow33 => "fesd33",
        }
    }
}

/// The code-page column of the font table: WE by default, EE for language 7, RU for language 8; `None` for the
/// CJK languages 9-11, whose bitmap fonts are not decoded.
pub fn code_page(language: u32) -> Option<&'static str> {
    match language {
        7 => Some("ee"),
        8 => Some("ru"),
        9..=11 => None,
        _ => Some("we"),
    }
}

/// The logo's file suffix by language: 1 `fr`, 4 `sp`, 9 `tc`, 10 `ch`, 11 `ja`, every other `en`.
pub fn logo_suffix(language: u32) -> &'static str {
    match language {
        1 => "fr",
        4 => "sp",
        9 => "tc",
        10 => "ch",
        11 => "ja",
        _ => "en",
    }
}

/// One background set: the screen image (palette indices, row-major, top row first), its palette (8-bit
/// components), the 64-level brightness table (`fade[level * 256 + dest]`, row 32 unchanged) and the blend table
/// (`ghost[src * 256 + dest]`).
#[derive(Clone, Debug)]
pub struct Backdrop {
    pub image: Vec<u8>,
    pub palette: Vec<[u8; 3]>,
    pub fade: Vec<u8>,
    pub ghost: Vec<u8>,
}

impl Backdrop {
    pub fn parse(
        image: &[u8],
        palette: &[u8],
        fade: &[u8],
        ghost: &[u8],
    ) -> Result<Self, LevelError> {
        let size = |data: &[u8], expected: usize| {
            if data.len() == expected {
                Ok(())
            } else {
                Err(LevelError::BadSize {
                    expected,
                    got: data.len(),
                })
            }
        };
        size(image, WIDTH * HEIGHT)?;
        size(palette, 256 * 4)?;
        size(fade, FADE_LEVELS * 256)?;
        size(ghost, 256 * 256)?;
        Ok(Backdrop {
            image: image.to_vec(),
            palette: palette
                .as_chunks::<4>()
                .0
                .iter()
                .map(|c| [c[0], c[1], c[2]])
                .collect(),
            fade: fade.to_vec(),
            ghost: ghost.to_vec(),
        })
    }

    /// `dest` seen through light level `level` (0..63, 32 unchanged).
    pub fn faded(&self, level: u8, dest: u8) -> u8 {
        self.fade[(level as usize).min(FADE_LEVELS - 1) * 256 + dest as usize]
    }

    /// `src` blended with `dest`.
    pub fn blended(&self, src: u8, dest: u8) -> u8 {
        self.ghost[src as usize * 256 + dest as usize]
    }
}

/// Everything the original-look menus draw.
#[derive(Clone, Debug)]
pub struct FrontEnd {
    pub backdrop: Backdrop,
    /// By `FontRole` index; each a 224-glyph bank, glyph = character - 0x20.
    pub fonts: Vec<SpriteBank>,
    /// Sprite 0 the logo, 1 a small mark drawn right of it.
    pub logo: SpriteBank,
    /// One light-level sprite: the logo's shadow.
    pub logo_shadow: SpriteBank,
    pub pointer: SpriteBank,
    /// 8 frames of 128x128 light levels.
    pub glow: SpriteBank,
    /// Tiles 0-10: the 16x16 box tiles, through the blend table.
    pub boxes: SpriteBank,
    /// 0 the track, 1 the knob, 2 the highlighted knob.
    pub slider: SpriteBank,
}

fn read(dir: &Path, name: &str) -> Result<Vec<u8>, LevelError> {
    let path = find_file(dir, name).unwrap_or_else(|| dir.join(name));
    Ok(std::fs::read(path)?)
}

impl FrontEnd {
    /// Background set `set` (0 the menus, 1 the start-up splash) and the fonts and logo for `language`, from the
    /// install's `data` directory. Fails for the CJK languages (`code_page`).
    pub fn load(data_dir: &Path, set: u8, language: u32) -> Result<Self, LevelError> {
        let dir = find_file(data_dir, "fenew").unwrap_or_else(|| data_dir.join("fenew"));
        let page = code_page(language).ok_or_else(|| {
            LevelError::BadFormat(format!("no menu font for language {language}"))
        })?;
        let backdrop = Backdrop::parse(
            &read(&dir, &format!("febackg{set}.dat"))?,
            &read(&dir, &format!("fepal{set}.dat"))?,
            &read(&dir, &format!("fefade{set}.dat"))?,
            &read(&dir, &format!("feghost{set}.dat"))?,
        )?;
        let bank = |name: &str| -> Result<SpriteBank, LevelError> {
            SpriteBank::parse(&read(&dir, name)?)
        };
        let fonts = FontRole::ALL
            .iter()
            .map(|r| bank(&format!("{}{page}.spr", r.stem())))
            .collect::<Result<Vec<_>, _>>()?;
        let suffix = logo_suffix(language);
        Ok(FrontEnd {
            backdrop,
            fonts,
            logo: bank(&format!("felgsp{suffix}.spr"))?,
            logo_shadow: bank(&format!("felgsd{suffix}.spr"))?,
            pointer: bank("fepointe.spr")?,
            glow: bank("fecursor.spr")?,
            boxes: bank("feboxes.spr")?,
            slider: bank("feslider.spr")?,
        })
    }

    pub fn font(&self, role: FontRole) -> &SpriteBank {
        &self.fonts[role as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_page_and_logo_by_language() {
        assert_eq!(code_page(0), Some("we"));
        assert_eq!(code_page(7), Some("ee"));
        assert_eq!(code_page(8), Some("ru"));
        assert_eq!(code_page(10), None);
        assert_eq!(logo_suffix(1), "fr");
        assert_eq!(logo_suffix(2), "en");
        assert_eq!(logo_suffix(11), "ja");
    }

    #[test]
    fn a_backdrop_needs_its_exact_sizes() {
        let image = vec![7u8; WIDTH * HEIGHT];
        let mut pal = vec![0u8; 1024];
        pal[4..8].copy_from_slice(&[10, 20, 30, 0]);
        let mut fade = vec![0u8; 64 * 256];
        fade[32 * 256 + 9] = 9;
        let mut ghost = vec![0u8; 65536];
        ghost[3 * 256 + 5] = 4;
        let b = Backdrop::parse(&image, &pal, &fade, &ghost).unwrap();
        assert_eq!(b.palette[1], [10, 20, 30]);
        assert_eq!(b.faded(32, 9), 9);
        assert_eq!(b.blended(3, 5), 4);
        assert!(Backdrop::parse(&image[1..], &pal, &fade, &ghost).is_err());
    }

    #[test]
    fn the_installed_front_end_loads() {
        let Some(data) = crate::install::find_install().map(|i| crate::install::subdir(&i, "data"))
        else {
            return;
        };
        let fe = FrontEnd::load(&data, 0, 0).unwrap();
        assert_eq!(fe.fonts.len(), 11);
        assert!(fe.fonts.iter().all(|f| f.sprites.len() == 224));
        assert_eq!(fe.glow.sprites.len(), 8);
        assert_eq!(fe.slider.sprites.len(), 3);
        assert_eq!(
            (fe.slider.sprites[0].width, fe.slider.sprites[0].height),
            (308, 19)
        );
        assert!(fe.boxes.sprites.len() >= 11);
        assert!(FrontEnd::load(&data, 0, 10).is_err(), "no CJK fonts");
    }
}
