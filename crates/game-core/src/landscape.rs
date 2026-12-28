//! The look of a map drawn with our own art: a family of ground, sea and sky colours, drawn by the client
//! (docs/specs/terrain-textures.md "Our landscapes"). An original level's follows from its theme number.

use crate::map::Lcg;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Landscape {
    #[default]
    Meadow,
    Jungle,
    Desert,
    Snow,
    Highland,
    Lava,
}

impl Landscape {
    pub const ALL: [Landscape; 6] = [
        Landscape::Meadow,
        Landscape::Jungle,
        Landscape::Desert,
        Landscape::Snow,
        Landscape::Highland,
        Landscape::Lava,
    ];

    /// The landscape of the game played with `seed`, the same on every peer. Its own draw: the game's are untouched.
    pub fn drawn(seed: u32) -> Self {
        let draw = Lcg(seed ^ 0x4C41_4E44).next_u32();
        Self::ALL[draw as usize % Self::ALL.len()]
    }

    /// The one nearest to the original's theme `theme` (0-35), for a level drawn with our own art; a meadow past them.
    pub fn of_theme(theme: u8) -> Self {
        match theme {
            0..=6 | 11 | 21..=24 | 26 | 28 => Landscape::Desert,
            7 | 8 | 27 => Landscape::Jungle,
            9 | 10 | 16 | 20 => Landscape::Highland,
            17 | 18 => Landscape::Snow,
            29 | 30 => Landscape::Lava,
            _ => Landscape::Meadow,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Landscape::Meadow => "meadow",
            Landscape::Jungle => "jungle",
            Landscape::Desert => "desert",
            Landscape::Snow => "snow",
            Landscape::Highland => "highland",
            Landscape::Lava => "lava",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|l| l.name().eq_ignore_ascii_case(name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_seed_always_draws_the_same_and_all_come_up_about_as_often() {
        assert_eq!(Landscape::drawn(7), Landscape::drawn(7));
        for l in Landscape::ALL {
            let n = (0..6000).filter(|&s| Landscape::drawn(s) == l).count();
            assert!((800..1200).contains(&n), "{l:?}: {n} of 6000");
        }
    }

    #[test]
    fn the_original_themes_cover_every_landscape() {
        for l in Landscape::ALL {
            assert!((0..36).any(|t| Landscape::of_theme(t) == l), "{l:?}");
        }
        assert_eq!(Landscape::of_theme(12), Landscape::Meadow);
        assert_eq!(Landscape::of_theme(17), Landscape::Snow);
        assert_eq!(Landscape::of_theme(29), Landscape::Lava);
        assert_eq!(Landscape::of_theme(200), Landscape::default());
    }

    #[test]
    fn each_is_found_by_its_name() {
        for l in Landscape::ALL {
            assert_eq!(Landscape::named(l.name()), Some(l));
        }
        assert_eq!(Landscape::named("Snow"), Some(Landscape::Snow));
        assert_eq!(Landscape::named("moon"), None);
    }
}
