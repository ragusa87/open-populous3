//! What the bank 0 objects are (identified by hand, see docs/specs/objects.md), and how the
//! tribe-coloured variants are laid out. Tribe order: 0 blue, 1 red, 2 yellow, 3 green.

use crate::anim::Outfit;

pub const TRIBES: u8 = 4;

/// Effects and map sprites ("PSFB", palette `pal0-0.dat`): plants, wood, fire, spell effects, icons.
pub const EFFECT_SPRITE_FILE: &str = "hfx0-0.dat";
/// A pile of logs (17 x 11) in `EFFECT_SPRITE_FILE`: a piece of wood on the ground. 22 is a flat
/// dark smear under it (its shadow, probably).
pub const WOOD_PILE_SPRITE: usize = 23;
/// Markers over people in `EFFECT_SPRITE_FILE` (docs/specs/rev/spell-art.md "Status markers over people"):
/// alpha sprites but the selection arrow. Low health: white sparkles circling (10 frames, 41 x 29).
pub const LOW_HEALTH_SPRITES: std::ops::RangeInclusive<usize> = 1489..=1498;
/// Shield: 3 rings (bright, medium, faint) x 5 sizes (32 x 16), ring `k` size `s` at `first + s + 5k`.
pub const SHIELD_SPRITES: std::ops::RangeInclusive<usize> = 1538..=1552;
/// Bloodlust: red bubbles (10 frames, 30 x 25).
pub const BLOODLUST_SPRITES: std::ops::RangeInclusive<usize> = 1478..=1487;
/// Hypnotised: a yellow ring turning, a halo (11 frames, 27 x 19).
pub const HYPNOSIS_SPRITES: std::ops::RangeInclusive<usize> = 1553..=1563;
/// The plants (scenery 7, 8, rev/camera.md "Scenery looks: plants and prayer heads"): one frame each in
/// `EFFECT_SPRITE_FILE`, a tuft of dry reeds (20 x 15) and reeds with flower heads (25 x 22).
pub const PLANT_SPRITES: [usize; 2] = [2, 3];
/// The yellow down arrow over the player's selected people (9 x 7, opaque).
pub const SELECTED_ARROW_SPRITE: usize = 53;
/// Volcano's decorative rolling rocks (rev/fire.md "Volcano rocks"): 4 opaque frames in
/// `EFFECT_SPRITE_FILE`, picked by position (`346 + ((x >> 6) + (z >> 6)) & 3`) so it seems to roll.
pub const VOLCANO_ROCK_SPRITES: std::ops::RangeInclusive<usize> = 346..=349;
/// The splash where someone goes into the sea, 16 frames over its 16-turn life (rev/people.md "Drowning
/// splash").
pub const SPLASH_SPRITES: std::ops::RangeInclusive<usize> = 1304..=1319;
/// Rock dust where something moves through the ground (effect 7/0x33, alpha), 20 frames over its 20 turns
/// (rev/worship.md "Dust while rising and sinking").
pub const GROUND_DUST_SPRITES: std::ops::RangeInclusive<usize> = 1160..=1179;
/// A whirlwind's funnel segments, one fixed frame each (alpha, tint 2), its dust puffs (8 frames over their 8 turns)
/// and the branch it tears off a tree (alpha, dark tints), rev/spell-effects.md "Whirlwind mechanics".
pub const WHIRLWIND_FUNNEL_SPRITES: std::ops::RangeInclusive<usize> = 1136..=1151;
pub const WHIRLWIND_DUST_SPRITES: std::ops::RangeInclusive<usize> = 1152..=1159;
pub const WHIRLWIND_BRANCH_SPRITES: std::ops::RangeInclusive<usize> = 1584..=1592;
/// Palette entries `data/alpha.dat` gives a whirlwind's tint 2 (gold) and its colour classes −2 (red-orange) and −1
/// (orange) in the Direct3D build (rev/spell-effects.md "Whirlwind mechanics").
pub const WHIRLWIND_GOLD: usize = 155;
pub const WHIRLWIND_RED: usize = 139;
pub const WHIRLWIND_ORANGE: usize = 153;
/// A small smoke puff (opaque, 16 x 16): 4 animated frames while it lives, then 4 thinning out
/// (rev/spell-effects.md "Land bridge smoke").
pub const PUFF_SPRITES: std::ops::RangeInclusive<usize> = 314..=321;
/// Teal unit figures (16 x 23) in `EFFECT_SPRITE_FILE`, in unit model order: brave, warrior, preacher,
/// spy, firewarrior, shaman. Identified by eye.
pub const UNIT_FIGURES: std::ops::RangeInclusive<usize> = 75..=80;
/// The Stats tab's row labels (17 x 23) in `EFFECT_SPRITE_FILE`: selected, idle, in a house, working, in a
/// boat, in a balloon.
pub const STATS_ROW_ICONS: [usize; 6] = [1084, 1085, 1086, 1087, 655, 1088];
/// Three people (24 x 16) in `EFFECT_SPRITE_FILE`, the Stats tab's icon (681 highlighted), also the population.
pub const PEOPLE_ICON: usize = 680;
/// A piece of wood in the tooltip (16 x 15) in `EFFECT_SPRITE_FILE`. 1598-1602 are rows of 3 to 11 of it,
/// one every 17 pixels, 4 to a line, the lines touching (docs/specs/sprites.md).
pub const TOOLTIP_WOOD_SPRITE: usize = 40;
pub const TOOLTIP_WOOD_PER_LINE: usize = 4;
/// The tooltip's buttons in `EFFECT_SPRITE_FILE`, each normal, hovered, pressed: dismantle a building,
/// build it again (undo the dismantling), get everyone off a vehicle.
pub const DISMANTLE_BUTTON: [usize; 3] = [49, 51, 50];
pub const REBUILD_BUTTON: [usize; 3] = [46, 48, 47];
pub const UNLOAD_BUTTON: [usize; 3] = [60, 61, 62];

/// Camp fire: a cross of four dark logs (tile 137) and two crossed flame boards (blended faces,
/// tile 92). Object 12 is the same with logs of tile 136, a third of it see-through (unknown use).
pub const CAMP_FIRE: usize = 0;
/// Atlas tile of the flame boards: alpha pixels (`blend::AlphaTable`), drawn by `Face::is_alpha` faces.
pub const FLAME_TILE: u16 = 92;
/// Totem (textured; 2 and 4 are untextured copies, 3 the rock-rotation animation frame).
pub const TOTEM: usize = 1;
pub const TOTEM_ANIMATED: usize = 3;
/// French "mort ailée" (winged death, the Angel of Death): 7 front (unused in flight); the flying angel's textured
/// poses, 100 beating its wings (morph keys 101-106) and 107 gliding, wings swept back (keys 108-113); 114-116 the
/// three transition frames between them (rev/angel-of-death.md "Angel of Death flight pose, wing beat and dive").
pub const WINGED_DEATH: usize = 7;
pub const WINGED_DEATH_BEATING: usize = 100;
pub const WINGED_DEATH_GLIDING: usize = 107;
/// The gliding key it is held on as it climbs out of its statue (same file, "Climb-out freeze").
pub const WINGED_DEATH_CLIMB_OUT: usize = 112;
pub const WINGED_DEATH_TRANSITION: [usize; 3] = [114, 115, 116];
/// Totem of the winged death, and the bird perched on top of it.
pub const WINGED_DEATH_TOTEM: usize = 19;
pub const WINGED_DEATH_PERCHED: usize = 21;
/// Stone prayer totem.
pub const PRAYER_TOTEM: usize = 20;
/// Stone placed around a reincarnation site (tribe-coloured, blue in the file).
pub const REINCARNATION_STONE: usize = 30;
pub const BOOK: usize = 31;
pub const SHIELD: usize = 32;
/// Trees: 60..=71.
pub const TREES: std::ops::RangeInclusive<usize> = 60..=71;
/// Stone head (83, 84 are untextured copies).
pub const STONE_HEAD: usize = 82;
/// Prison holding the shaman until freed (some levels).
pub const PRISON: usize = 94;
/// Totem poles (three variants).
pub const TOTEM_POLES: [usize; 3] = [187, 188, 189];
/// Pyramid of knowledge: unlocks a spell or a building. Three frames of one mesh (same faces, moved
/// points, objects.md): door open, door closed, door closed with the top folded (spent).
pub const KNOWLEDGE_PYRAMID: usize = 191;
pub const KNOWLEDGE_PYRAMID_CLOSED: usize = 192;
pub const KNOWLEDGE_PYRAMID_FOLDED: usize = 193;
/// Boat (blue) and airship.
pub const BOAT: usize = 181;
pub const AIRSHIP: usize = 182;

/// Buildings stored as 4 consecutive objects, one per tribe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Building {
    DrumTower,
    BoatHut,
    AirshipHut,
    SpyHut,
    PrayerHut,
    FirewarriorTraining,
    WarriorTraining,
}

impl Building {
    fn blue(self) -> usize {
        match self {
            Building::DrumTower => 117,
            Building::BoatHut => 121,
            Building::AirshipHut => 125,
            Building::SpyHut => 129,
            Building::PrayerHut => 133,
            Building::FirewarriorTraining => 137,
            Building::WarriorTraining => 141,
        }
    }

    pub fn object(self, tribe: u8) -> usize {
        self.blue() + (tribe % TRIBES) as usize
    }
}

/// Villager hut: 3 styles x 4 tribes x 3 sizes (simple, double, triple), from object 145.
pub fn villager_hut(style: u8, tribe: u8, size: u8) -> usize {
    145 + (style % 3) as usize * 12 + (tribe % TRIBES) as usize * 3 + size.clamp(1, 3) as usize - 1
}

/// Atlas tiles drawn in blue; the red, yellow and green versions follow them (`tile + tribe`).
/// Derived by comparing the tribe series face by face, plus the site stone glyph (194).
pub const BLUE_TILES: [u16; 11] = [16, 24, 32, 40, 44, 104, 112, 154, 186, 194, 226];

/// The tile to draw for `tribe` (objects are stored in blue).
pub fn tribe_tile(tile: u16, tribe: u8) -> u16 {
    if BLUE_TILES.contains(&tile) {
        tile + (tribe % TRIBES) as u16
    } else {
        tile
    }
}

/// Shaman animations in `VSTART-0.ANI`, identified by eye: 4 consecutive ones per action,
/// one per tribe (the shaman's colours are drawn in, not layered).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShamanAnim {
    /// Standing, breathing (5 frames).
    Idle,
    /// Staff swing (4 frames).
    Strike,
    /// Flying horizontally, arms spread, as when blown by a whirlwind (4 frames).
    Flying,
    /// Jumps up with lightning in the hands (12 frames).
    Cast,
    /// Kick (5 frames).
    Kick,
    /// Falling down a slope, tumbling (4 frames).
    Tumble,
    /// Walking (8 frames).
    Walk,
    /// Moving the magic wand (1 frame): not drawn by anything yet.
    Wand,
    /// Knocked down flat on her back (8 frames).
    Fall,
    /// Kneeling on one knee (1 frame): used for praying.
    Kneel,
    /// Struck by lightning, carbonized (4 frames, the same for every tribe): never drawn, as in the original.
    Carbonized,
}

impl ShamanAnim {
    fn blue(self) -> usize {
        match self {
            ShamanAnim::Idle => 53,
            ShamanAnim::Strike => 57,
            ShamanAnim::Flying => 61,
            ShamanAnim::Cast => 65,
            ShamanAnim::Kick => 69,
            ShamanAnim::Tumble => 73,
            ShamanAnim::Walk => 77,
            ShamanAnim::Wand => 81,
            ShamanAnim::Fall => 85,
            ShamanAnim::Kneel => 93,
            ShamanAnim::Carbonized => 98,
        }
    }

    pub fn anim(self, tribe: u8) -> usize {
        match self {
            ShamanAnim::Carbonized => self.blue(),
            _ => self.blue() + (tribe % TRIBES) as usize,
        }
    }
}

/// The 3D object a tree is drawn with: tree types 0-5 (scenery models 1-6) are objects 13-18
/// (cone pine, weeping tree, big weeping tree, pine, then copies of 14 and 15), confirmed on level 19;
/// the other tree objects, 60-71 (twisted bonsai-like trees, round, cone, palm), follow as types 6-17,
/// probably other landscapes' trees (which theme uses which is unknown).
pub fn tree_object(tree_type: u8) -> usize {
    match tree_type {
        0..=5 => 13 + tree_type as usize,
        t => 60 + (t as usize - 6) % 12,
    }
}

/// The bank 0 object a tree of `tree_type` is drawn with on a level of object bank `bank` (header byte
/// 97, objects.md): banks 3-6 have three trees each, bank 0's 60-62, 63-65, 66-68, 69-71; banks 2 and
/// 7 have bank 0's 13-15; in those banks scenery models 4-6 are copies of 1-3. Bank 0 and the types
/// past the scenery models: `tree_object`.
///
/// The convention to follow for any other raw scenery/model number read straight off a `Thing` and
/// drawn with the client's fixed bank-0 catalog (objects.md "Banks": we stay on bank 0, trees are the
/// one object kind that still needs translating per the level's own bank byte) - a future scenery
/// models 7/8 ("plant 1, plant 2", docs/todo/wood.md "Wood") or general model 9 ("building add-on", docs/todo/buildings.md
/// "Buildings") lookup should add its own small `_in_bank(bank, raw) -> usize` next to this one rather
/// than assume bank 0's own numbering always applies.
pub fn tree_object_in_bank(bank: u8, tree_type: u8) -> usize {
    match (bank, tree_type) {
        (3..=6, 0..=5) => 60 + 3 * (bank as usize - 3) + tree_type as usize % 3,
        (2 | 7, 0..=5) => 13 + tree_type as usize % 3,
        _ => tree_object(tree_type),
    }
}

/// Tree types: 6 scenery models plus the 12 other tree objects.
pub const TREE_TYPES: u8 = 18;

/// Braves, warriors, firewarriors and spies share one tribesman body, drawn blue (tribe 0) with
/// tribe colour layers and an outfit layer per unit type (`anim::Outfit`), identified by eye.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PersonAnim {
    /// Standing, breathing (6 frames).
    Stand,
    /// Walking (4 frames).
    Walk,
    /// Kneeling, arms raised (6 frames): used for praying.
    Kneel,
    /// Struck down onto its back (8 frames, the last lying).
    Fall,
    /// Lying, its spirit rising (5 frames): drowning.
    Drown,
    /// Flung through the air, arms spread (4 frames).
    Flung,
    /// Falling down a slope, tumbling (4 frames).
    Tumble,
    /// Crouch, both arms straight up (frame `ARMS_UP_FRAME`), leap, land (4 frames): its arms-up
    /// frame is held for stranded units.
    ArmsUp,
    /// Brave cutting wood with an axe (4 frames).
    Chop,
    /// Brave walking with a piece of wood (4 frames).
    CarryWalk,
    /// Brave standing with a piece of wood (1 frame).
    CarryStand,
    /// Running away, as from a swarm of bees (4 frames).
    RunAway,
    /// A swinging blow that knocks the other back; also a challenge's shove.
    Strike,
    /// A blow traded with the other.
    Trade,
    /// A kick the other cannot return.
    Kick,
    /// Struck in a fight.
    Hit,
    /// Shoved away, tilted (1 frame).
    Shoved,
    /// A firewarrior throwing fire (5 frames).
    Throw,
    /// Sitting, pedalling a vehicle (4 frames).
    Pedal,
    /// Sitting down, listening to a preacher (6 frames).
    Listen,
    /// Preaching: gestures with its free arm while holding the book open (anim 22); the sermon's other phases
    /// are `PreachRaise`, `PreachHold` and `PreachHigh` (anim 24 is never used, rev/preach.md "Sermon and
    /// wildmen timings").
    Preach,
    /// A preacher raising its book as a round of its sermon starts (anim 20, once).
    PreachRaise,
    /// A preacher holding its book across the chest (anim 21).
    PreachHold,
    /// A preacher's other gesture: both arms up, the book held high (anim 23).
    PreachHigh,
    /// Struck by lightning, carbonized (4 frames, wildmen and followers - unit-art.md): every material drawn black
    /// in post, like the magenta key.
    Carbonized,
    /// A challenge's waiting target hiding its eyes (8 frames): one of 3 taunts, brave only (`Pose::Taunt*`).
    TauntHide,
    /// A challenge's waiting target waving an arm (9 frames): one of 3 taunts, brave only.
    TauntWave,
    /// A challenge's waiting target crouching then punching, not a fight move (7 frames): one of 3
    /// taunts, brave only.
    TauntPunch,
    /// Bored while standing: a brave scratches (rev/people.md "Bored poses").
    Scratch,
    /// Bored while standing: a firewarrior does push-ups, firewarrior gear drawn in ("Bored poses").
    Pushup,
    /// Bored while standing: a warrior does push-ups, headband drawn in ("Bored poses").
    PushupHeadband,
    /// A spy juggles (animations.md 92; what triggers it is untraced).
    Juggle,
    /// A spy setting a building on fire (animations.md 17; the spy's and the firewarrior's outfits only).
    SetFire,
}

/// The frame of `PersonAnim::ArmsUp` standing with both arms up.
pub const ARMS_UP_FRAME: usize = 1;

impl PersonAnim {
    pub fn anim(self) -> usize {
        match self {
            PersonAnim::Stand => 6,
            PersonAnim::Walk => 5,
            PersonAnim::Kneel => 8,
            PersonAnim::Fall => 38,
            PersonAnim::Drown => 40,
            PersonAnim::Flung => 19,
            PersonAnim::Tumble => 37,
            PersonAnim::ArmsUp => 12,
            PersonAnim::Chop => 11,
            PersonAnim::CarryWalk => 9,
            PersonAnim::CarryStand => 10,
            PersonAnim::RunAway => 52,
            PersonAnim::Strike => 15,
            PersonAnim::Trade => 13,
            PersonAnim::Kick => 25,
            PersonAnim::Hit => 14,
            PersonAnim::Shoved => 16,
            PersonAnim::Throw => 7,
            PersonAnim::Pedal => 51,
            PersonAnim::Listen => 18,
            PersonAnim::Preach => 22,
            PersonAnim::PreachRaise => 20,
            PersonAnim::PreachHold => 21,
            PersonAnim::PreachHigh => 23,
            PersonAnim::Carbonized => 97,
            PersonAnim::TauntHide => 48,
            PersonAnim::TauntWave => 49,
            PersonAnim::TauntPunch => 50,
            PersonAnim::Scratch => 89,
            PersonAnim::Pushup => 90,
            PersonAnim::PushupHeadband => 91,
            PersonAnim::Juggle => 92,
            PersonAnim::SetFire => 17,
        }
    }
}

/// Outfits over the tribesman body: braves wear none. Firewarrior: horned skull helmet, fire in the
/// hands. Warrior: headband, grey vest. Spy: long dark hair. Preacher (monk): grey pointed helmet,
/// armour, pink shoulder pads.
pub const OUTFIT_FIREWARRIOR: Outfit = Outfit {
    flags: 0x20,
    bits: 1,
};
pub const OUTFIT_WARRIOR: Outfit = Outfit {
    flags: 0x20,
    bits: 2,
};
pub const OUTFIT_SPY: Outfit = Outfit {
    flags: 0x20,
    bits: 3,
};
pub const OUTFIT_PREACHER: Outfit = Outfit {
    flags: 0x30,
    bits: 1,
};

/// Wildmen (neutral, no layers): their own small set of animations, identified by eye.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WildmanAnim {
    /// Standing (1 frame).
    Stand,
    /// Walking (4 frames).
    Walk,
    /// Eating fruit at a tree (3 frames): not drawn by anything yet.
    Eat,
    /// Drinking water, still (1 frame): used for praying.
    Sit,
    /// Drinking water, animated (3 frames): not drawn by anything yet, `Sit` is a single still frame of it.
    Drink,
    /// Flung through the air, arms spread (4 frames): also used for drowning.
    Flung,
    /// Falling down a slope, tumbling (4 frames): also used for dying (no death anim known).
    Tumble,
}

impl WildmanAnim {
    pub fn anim(self) -> usize {
        match self {
            WildmanAnim::Stand => 1,
            WildmanAnim::Walk => 0,
            WildmanAnim::Eat => 2,
            WildmanAnim::Sit => 3,
            WildmanAnim::Drink => 4,
            WildmanAnim::Flung => 31,
            WildmanAnim::Tumble => 47,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tree_types_to_objects() {
        assert_eq!(
            (tree_object(0), tree_object(1), tree_object(5)),
            (13, 14, 18)
        );
        assert_eq!((tree_object(6), tree_object(17)), (60, 71));
    }

    #[test]
    fn a_levels_object_bank_picks_its_trees() {
        assert_eq!(
            (
                tree_object_in_bank(6, 0),
                tree_object_in_bank(6, 1),
                tree_object_in_bank(6, 2)
            ),
            (69, 70, 71)
        );
        assert_eq!(
            tree_object_in_bank(6, 5),
            71,
            "model 6 is a copy of model 3"
        );
        assert_eq!(tree_object_in_bank(3, 3), 60);
        assert_eq!(tree_object_in_bank(2, 4), 14);
        assert_eq!(tree_object_in_bank(0, 3), 16, "bank 0 has its own pine");
        assert_eq!(
            tree_object_in_bank(6, 7),
            tree_object(7),
            "generated types as before"
        );
    }

    #[test]
    fn buildings_follow_tribe_order() {
        assert_eq!(Building::DrumTower.object(0), 117);
        assert_eq!(Building::DrumTower.object(3), 120);
        assert_eq!(Building::BoatHut.object(1), 122);
        assert_eq!(Building::WarriorTraining.object(0), 141);
    }

    #[test]
    fn villager_huts_match_the_identified_objects() {
        assert_eq!(villager_hut(0, 0, 1), 145);
        assert_eq!(villager_hut(0, 0, 3), 147);
        assert_eq!(villager_hut(0, 1, 1), 148);
        assert_eq!(villager_hut(0, 2, 1), 151);
        assert_eq!(villager_hut(0, 3, 1), 154);
        assert_eq!(villager_hut(1, 0, 1), 157);
        assert_eq!(villager_hut(1, 1, 1), 160);
        assert_eq!(villager_hut(1, 3, 1), 166);
        assert_eq!(villager_hut(2, 0, 1), 169);
        assert_eq!(villager_hut(2, 3, 3), 180);
    }

    #[test]
    fn shaman_anims_follow_tribe_order() {
        assert_eq!(ShamanAnim::Idle.anim(0), 53);
        assert_eq!(ShamanAnim::Idle.anim(3), 56);
        assert_eq!(ShamanAnim::Walk.anim(1), 78);
        assert_eq!(ShamanAnim::Wand.anim(0), 81);
        assert_eq!(ShamanAnim::Fall.anim(2), 87);
        assert_eq!(ShamanAnim::Kneel.anim(3), 96);
        assert_eq!(ShamanAnim::Carbonized.anim(3), 98, "one for all tribes");
    }

    #[test]
    fn wildman_anims_match_the_identified_indices() {
        assert_eq!(
            (WildmanAnim::Walk.anim(), WildmanAnim::Stand.anim()),
            (0, 1)
        );
        assert_eq!(
            (
                WildmanAnim::Eat.anim(),
                WildmanAnim::Sit.anim(),
                WildmanAnim::Drink.anim()
            ),
            (2, 3, 4)
        );
        assert_eq!(
            (WildmanAnim::Flung.anim(), WildmanAnim::Tumble.anim()),
            (31, 47)
        );
    }

    #[test]
    fn only_blue_tiles_change_colour() {
        assert_eq!(tribe_tile(226, 1), 227);
        assert_eq!(tribe_tile(194, 3), 197);
        assert_eq!(tribe_tile(224, 2), 224, "plain stone");
        assert_eq!(tribe_tile(24, 0), 24);
    }
}
