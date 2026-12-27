//! The look of a map of ours (generated maps, sandboxes): a family of ground, sea and sky colours, drawn by the client
//! (docs/specs/terrain-textures.md "Our landscapes"). An original level has its theme number instead.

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
    fn each_is_found_by_its_name() {
        for l in Landscape::ALL {
            assert_eq!(Landscape::named(l.name()), Some(l));
        }
        assert_eq!(Landscape::named("Snow"), Some(Landscape::Snow));
        assert_eq!(Landscape::named("moon"), None);
    }
}
