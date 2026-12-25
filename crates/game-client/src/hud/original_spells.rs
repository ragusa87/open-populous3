//! The Spells page of the original panel (rev/ui.md "Side panel": spell tile state): gold tiles, grey ones
//! for a spell held only through gifted charges, the spell's dark / faded / bright glyph and a pip per charge. The
//! tiles are `spells.rs`'s own (`Tile`, `ChargeBar`), so selecting, pausing and casting are the same as on ours.

use super::frames::FrameSet;
use super::original_panel::{Framed, Held, rect, stretched};
use super::panel_tooltip::HelpText;
use super::spells::{
    ChargeBar, GivenOnly, ROWS, STAND_INS, SelectedSpell, Tile, UnlessGiven, player_book,
};
use crate::tooltip::IconImages;
use crate::ui_button::Interaction;
use crate::world::CurrentMap;
use bevy::prelude::*;
use game_core::spell_book::{Availability, MAX_CHARGES, SpellKind, SpellSlot};

/// A tile's size and the columns of a full row, in 640x480 units.
const TILE: (f32, f32) = (31.0, 43.0);
const COLUMNS: [f32; 3] = [2.0, 34.0, 66.0];
/// The single player's top row: two tiles.
const TOP_ROW: [f32; 2] = [18.0, 50.0];
/// The first row's y and the rows' spacing; the first row's y is a guess (the page's frame is 4 high).
const FIRST_ROW: f32 = 208.0;
const ROW_STEP: f32 = 44.0;
/// Where the page (`original_panel`'s `TabContent`) starts.
const PAGE_TOP: f32 = 206.0;
/// The tile frames: gold and grey, each normal, hovered, pressed.
const GOLD: [usize; 3] = [821, 830, 839];
const GREY: [usize; 3] = [510, 519, 528];
/// A pip's size, and the step from one to the next [guess: the gap is not traced].
const PIP: (f32, f32) = (4.0, 6.0);
const PIP_STEP: f32 = 6.0;
/// Pips: a charge (blue), a gifted charge (red), room left on a gold tile (and pressed), on a grey tile (and pressed).
const PIP_CHARGE: usize = 54;
const PIP_GIFT: usize = 65;
const PIP_EMPTY_GOLD: [usize; 2] = [55, 68];
const PIP_EMPTY_GREY: [usize; 2] = [66, 67];
/// The "?" of a spell to discover, centred; it and the tile's frame drawn translucent (a disabled widget).
const UNKNOWN_GLYPH: usize = 1056;

/// A spell tile's tooltip (language text): its spell's from 814 (Blast, models 2-17 in order, then Magical Shield,
/// Teleport, Armageddon, Bloodlust), 834 for one to discover, none for an empty slot.
pub fn help_id(slot: &SpellSlot) -> Option<usize> {
    match slot.availability {
        Availability::Hidden => None,
        Availability::Discoverable => Some(834),
        _ => Some(match slot.kind {
            SpellKind::MagicalShield => 830,
            SpellKind::Teleport => 831,
            SpellKind::Armageddon => 832,
            SpellKind::Bloodlust => 833,
            k => 812 + k.model() as usize,
        }),
    }
}

/// The tile's frame colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Frame {
    Gold,
    Grey,
}

/// Which of a spell's three glyphs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Dark,
    Faded,
    Bright,
}

/// What a tile shows: nothing (an empty slot), the "?" of a spell to discover, or the spell.
#[derive(Clone, Debug, PartialEq)]
pub enum TileShows {
    Empty,
    Unknown,
    Spell {
        frame: Frame,
        glyph: Option<usize>,
        pips: Vec<usize>,
    },
}

/// A spell's dark, faded and bright glyphs (`hfx0-0.dat`): Armageddon 354, models 2-17 in order from 355, Teleport
/// 371, each group 18 apart; Magical Shield 408-410 and Bloodlust 411-413.
pub fn glyphs(kind: SpellKind) -> [usize; 3] {
    let dark = match kind {
        SpellKind::Armageddon => 354,
        SpellKind::Teleport => 371,
        SpellKind::MagicalShield => return [408, 409, 410],
        SpellKind::Bloodlust => return [411, 412, 413],
        k => 353 + k.model() as usize,
    };
    [dark, dark + 18, dark + 36]
}

/// The tile of `slot` (the exe's states 0/1/3/4): charges and gifted charges (ours: a `Provided` spell's shots are
/// gifted), pressed while a mouse button is held on it. The glyph is bright when pressed, faded without a charge
/// unless paused (the original's "blocked" bit, read as the right-click toggle as the spec guesses), else dark.
pub fn tile_shows(slot: &SpellSlot, pressed: bool) -> TileShows {
    let room = slot.stats.max_charges.min(MAX_CHARGES);
    let (charges, gifted, learned) = match slot.availability {
        Availability::Hidden => return TileShows::Empty,
        Availability::Discoverable => return TileShows::Unknown,
        Availability::Provided { shots } => (shots, shots, false),
        Availability::Known => (slot.charges, slot.gifted, true),
        Availability::Unlimited => (room, 0, true),
    };
    if charges == 0 && !learned {
        return TileShows::Empty;
    }
    let frame = if learned { Frame::Gold } else { Frame::Grey };
    let look = match (pressed, charges > 0 || slot.paused) {
        (true, _) => Look::Bright,
        (false, true) => Look::Dark,
        (false, false) => Look::Faded,
    };
    let empty = match frame {
        Frame::Gold => PIP_EMPTY_GOLD,
        Frame::Grey => PIP_EMPTY_GREY,
    }[usize::from(pressed)];
    let pips = (0..room.max(charges))
        .map(|i| {
            if i >= charges {
                empty
            } else if i < gifted {
                PIP_GIFT
            } else {
                PIP_CHARGE
            }
        })
        .collect();
    TileShows::Spell {
        frame,
        glyph: Some(glyphs(slot.kind)[look as usize]),
        pips,
    }
}

/// The frame sets of a tile colour.
fn frame_sets(frame: Frame) -> Framed {
    let s = match frame {
        Frame::Gold => GOLD,
        Frame::Grey => GREY,
    };
    Framed::new(
        TILE.0 as usize,
        TILE.1 as usize,
        FrameSet::nine(s[0]),
        FrameSet::nine(s[1]),
        FrameSet::nine(s[2]),
    )
}

/// A disabled tile keeps its normal frame whatever the mouse does.
fn disabled_look(framed: Framed, disabled: bool) -> Framed {
    if disabled {
        Framed::new(
            framed.size.0,
            framed.size.1,
            framed.normal,
            framed.normal,
            framed.normal,
        )
    } else {
        framed
    }
}

/// An image drawn translucent while its widget is disabled.
fn set_alpha(image: &mut ImageNode, disabled: bool) {
    let alpha = if disabled {
        super::original_followers::DISABLED_ALPHA
    } else {
        1.0
    };
    if image.color.alpha() != alpha {
        image.color = Color::WHITE.with_alpha(alpha);
    }
}

/// The top row's x for each of its three places (Angel of Death, Volcano, an extra spell), by whether the extra is
/// there: two tiles centred as the single player's panel, else three as a full row [guess: where the original puts
/// Armageddon is untraced; Teleport is ours].
pub fn top_row(extra: bool) -> [Option<f32>; 3] {
    match extra {
        false => [Some(TOP_ROW[0]), Some(TOP_ROW[1]), None],
        true => COLUMNS.map(Some),
    }
}

/// The third place of the top row: Armageddon when the level gives it, else Teleport (sandboxes).
const EXTRAS: [SpellKind; 2] = [SpellKind::Armageddon, SpellKind::Teleport];

#[derive(Component)]
struct TopRow(usize);
#[derive(Component)]
struct Glyph(usize);
#[derive(Component)]
struct Pip(usize, u8);

pub struct OriginalSpellsPlugin;

impl Plugin for OriginalSpellsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                place_top_row,
                update_tiles.before(super::original_panel::DrawFrames),
            ),
        );
    }
}

/// Spawns the tiles of `slots` in the page `c` (its top at `PAGE_TOP`).
pub fn spawn(c: &mut ChildSpawnerCommands, slots: &[SpellSlot]) {
    let slot_of = |kind: SpellKind| slots.iter().position(|s| s.kind == kind);
    for (r, kinds) in ROWS.iter().enumerate() {
        let y = FIRST_ROW + ROW_STEP * r as f32 - PAGE_TOP;
        for (k, &kind) in kinds.iter().enumerate() {
            let Some(i) = slot_of(kind) else { continue };
            let x = if r == 0 { TOP_ROW[k] } else { COLUMNS[k] };
            let stand_in = STAND_INS
                .iter()
                .find(|s| s.1 == kind)
                .and_then(|s| slot_of(s.0));
            if let Some(j) = stand_in {
                spawn_tile(c, j, x, y).insert(GivenOnly(vec![j]));
            }
            let mut tile = spawn_tile(c, i, x, y);
            if let Some(j) = stand_in {
                tile.insert(UnlessGiven(j));
            }
            if r == 0 {
                tile.insert(TopRow(k));
            }
        }
    }
    let extras: Vec<usize> = EXTRAS.iter().filter_map(|&k| slot_of(k)).collect();
    for (n, &i) in extras.iter().enumerate() {
        let mut tile = spawn_tile(c, i, COLUMNS[2], FIRST_ROW - PAGE_TOP);
        tile.insert((TopRow(2), GivenOnly(vec![i])));
        if n > 0 {
            tile.insert(UnlessGiven(extras[0]));
        }
    }
}

fn spawn_tile<'a>(c: &'a mut ChildSpawnerCommands, i: usize, x: f32, y: f32) -> EntityCommands<'a> {
    let mut tile = c.spawn((
        Tile(i),
        crate::ui_button::button(),
        HelpText::default(),
        frame_sets(Frame::Gold),
        Held::default(),
        stretched(Handle::default()),
        rect(x, y, TILE.0, TILE.1),
    ));
    tile.with_children(|t| {
        for n in 0..MAX_CHARGES {
            t.spawn((
                Pip(i, n),
                stretched(Handle::default()),
                rect(0.0, 3.0, PIP.0, PIP.1),
                Pickable::IGNORE,
            ));
        }
        t.spawn((
            Glyph(i),
            stretched(Handle::default()),
            rect(1.5, 10.0, 28.0, 25.0),
            Pickable::IGNORE,
        ));
        let bar = crate::progress_bar::ProgressBar::horizontal(crate::progress_bar::FILL, true);
        crate::progress_bar::spawn(t, bar, rect(4.0, 37.0, 23.0, 3.0)).insert(ChargeBar(i));
    });
    tile
}

/// The top row's tiles placed for whether an extra spell is given (`top_row`).
fn place_top_row(map: Res<CurrentMap>, mut tiles: Query<(&TopRow, &mut Node)>) {
    let book = player_book(&map.0);
    let extra = EXTRAS.iter().any(|&k| {
        book.slot(k)
            .is_some_and(|s| s.availability != Availability::Hidden)
    });
    let xs = top_row(extra);
    for (place, mut node) in &mut tiles {
        let Some(x) = xs[place.0] else { continue };
        let left = super::original_panel::ux(x);
        if node.left != left {
            node.left = left;
        }
    }
}

#[allow(clippy::type_complexity)]
fn update_tiles(
    map: Res<CurrentMap>,
    selected: Res<SelectedSpell>,
    mut tiles: Query<(
        &Tile,
        &Interaction,
        &mut Framed,
        &mut Held,
        &mut Visibility,
        &mut HelpText,
        &mut ImageNode,
    )>,
    mut glyphs: Query<(&Glyph, &mut ImageNode, &mut Node), (Without<Pip>, Without<Tile>)>,
    mut pips: Query<
        (&Pip, &mut ImageNode, &mut Node, &mut Visibility),
        (Without<Glyph>, Without<Tile>),
    >,
    mut icons: ResMut<IconImages>,
    mut images: ResMut<Assets<Image>>,
) {
    let book = player_book(&map.0);
    let mut shows: Vec<Option<TileShows>> = vec![None; book.slots.len()];
    for (tile, interaction, mut framed, mut held, mut vis, mut help, mut image) in &mut tiles {
        let slot = &book.slots[tile.0];
        let s = tile_shows(slot, *interaction == Interaction::Pressed);
        let frame = match &s {
            TileShows::Spell { frame, .. } => *frame,
            _ => Frame::Gold,
        };
        let disabled = s == TileShows::Unknown;
        let want = disabled_look(frame_sets(frame), disabled);
        set_alpha(&mut image, disabled);
        if framed.normal != want.normal || framed.hovered != want.hovered {
            *framed = want;
        }
        held.set_if_neq(Held(selected.0 == Some(slot.kind) && s != TileShows::Empty));
        vis.set_if_neq(if s == TileShows::Empty {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
        help.set_if_neq(HelpText(
            help_id(slot)
                .filter(|_| s != TileShows::Empty)
                .map(|id| (id, Vec::new())),
        ));
        shows[tile.0] = Some(s);
    }
    for (glyph, mut image, mut node) in &mut glyphs {
        let (index, size) = match &shows[glyph.0] {
            Some(TileShows::Spell { glyph: Some(g), .. }) => (*g, None),
            Some(TileShows::Unknown) => (
                UNKNOWN_GLYPH,
                icons.sprite(UNKNOWN_GLYPH, &mut images).map(|s| s.1),
            ),
            _ => continue,
        };
        if let Some((h, _)) = icons
            .sprite(index, &mut images)
            .filter(|(h, _)| image.image != *h)
        {
            image.image = h;
        }
        set_alpha(&mut image, size.is_some());
        let (w, h) = size.map_or((28.0, 25.0), |s| (s.x, s.y));
        let at = rect(
            (TILE.0 - w) / 2.0,
            if size.is_some() {
                (TILE.1 - h) / 2.0
            } else {
                10.0
            },
            w,
            h,
        );
        if node.width != at.width || node.top != at.top {
            (node.left, node.top, node.width, node.height) = (at.left, at.top, at.width, at.height);
        }
    }
    for (pip, mut image, mut node, mut vis) in &mut pips {
        let list = match &shows[pip.0] {
            Some(TileShows::Spell { pips, .. }) => pips.as_slice(),
            _ => &[],
        };
        let Some(&index) = list.get(pip.1 as usize) else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        vis.set_if_neq(Visibility::Inherited);
        if let Some((h, _)) = icons
            .sprite(index, &mut images)
            .filter(|(h, _)| image.image != *h)
        {
            image.image = h;
        }
        let left = super::original_panel::ux(pip_x(list.len(), pip.1 as usize));
        if node.left != left {
            node.left = left;
        }
    }
}

/// The x of pip `i` of `n` in a tile, the row centred.
pub fn pip_x(n: usize, i: usize) -> f32 {
    let row = PIP_STEP * n.saturating_sub(1) as f32 + PIP.0;
    (TILE.0 - row) / 2.0 + PIP_STEP * i as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot(kind: SpellKind, a: Availability, charges: u8) -> SpellSlot {
        let mut s = SpellSlot::new(kind, a);
        s.charges = charges;
        s
    }

    #[test]
    fn the_glyph_groups_follow_the_spell_models() {
        assert_eq!(glyphs(SpellKind::Armageddon), [354, 372, 390]);
        assert_eq!(glyphs(SpellKind::Blast), [355, 373, 391]);
        assert_eq!(glyphs(SpellKind::Teleport), [371, 389, 407]);
        assert_eq!(glyphs(SpellKind::Bloodlust), [411, 412, 413]);
        let darks: std::collections::BTreeSet<usize> = SpellKind::ALL
            .iter()
            .map(|&k| glyphs(k)[0])
            .filter(|&g| g < 372)
            .collect();
        assert_eq!(darks, (354..=371).collect(), "354-371, each once");
    }

    #[test]
    fn a_tile_per_state() {
        assert_eq!(
            tile_shows(&slot(SpellKind::Blast, Availability::Hidden, 0), false),
            TileShows::Empty
        );
        assert_eq!(
            tile_shows(
                &slot(SpellKind::Blast, Availability::Discoverable, 0),
                false
            ),
            TileShows::Unknown
        );
        let known = tile_shows(&slot(SpellKind::Blast, Availability::Known, 2), false);
        assert_eq!(
            known,
            TileShows::Spell {
                frame: Frame::Gold,
                glyph: Some(355),
                pips: vec![54, 54, 55, 55]
            }
        );
        let empty = tile_shows(&slot(SpellKind::Blast, Availability::Known, 0), false);
        assert_eq!(
            empty,
            TileShows::Spell {
                frame: Frame::Gold,
                glyph: Some(373),
                pips: vec![55; 4]
            },
            "faded, no charge"
        );
        let pressed = tile_shows(&slot(SpellKind::Blast, Availability::Known, 0), true);
        assert_eq!(
            pressed,
            TileShows::Spell {
                frame: Frame::Gold,
                glyph: Some(391),
                pips: vec![68; 4]
            },
            "bright while held"
        );
    }

    #[test]
    fn a_gift_is_a_grey_tile_with_red_pips_and_vanishes_once_spent() {
        let gift = tile_shows(
            &slot(SpellKind::Blast, Availability::Provided { shots: 1 }, 0),
            false,
        );
        assert_eq!(
            gift,
            TileShows::Spell {
                frame: Frame::Grey,
                glyph: Some(355),
                pips: vec![65, 66, 66, 66]
            }
        );
        assert_eq!(
            tile_shows(
                &slot(SpellKind::Blast, Availability::Provided { shots: 0 }, 0),
                false
            ),
            TileShows::Empty
        );
    }

    #[test]
    fn a_paused_spell_keeps_its_dark_glyph() {
        let mut s = slot(SpellKind::Blast, Availability::Known, 0);
        s.paused = true;
        assert!(matches!(
            tile_shows(&s, false),
            TileShows::Spell {
                glyph: Some(355),
                ..
            }
        ));
    }

    #[test]
    fn the_spell_tooltips_follow_the_models() {
        assert_eq!(
            help_id(&slot(SpellKind::Blast, Availability::Known, 0)),
            Some(814)
        );
        assert_eq!(
            help_id(&slot(SpellKind::AngelOfDeath, Availability::Known, 0)),
            Some(825)
        );
        assert_eq!(
            help_id(&slot(SpellKind::Convert, Availability::Known, 0)),
            Some(829)
        );
        assert_eq!(
            help_id(&slot(SpellKind::Bloodlust, Availability::Known, 0)),
            Some(833)
        );
        assert_eq!(
            help_id(&slot(SpellKind::Blast, Availability::Discoverable, 0)),
            Some(834)
        );
        assert_eq!(
            help_id(&slot(SpellKind::Blast, Availability::Hidden, 0)),
            None
        );
    }

    #[test]
    fn the_top_row_makes_room_for_an_extra_spell() {
        assert_eq!(top_row(false), [Some(18.0), Some(50.0), None]);
        assert_eq!(top_row(true), [Some(2.0), Some(34.0), Some(66.0)]);
    }

    #[test]
    fn the_pips_are_centred() {
        assert_eq!(pip_x(1, 0), 13.5);
        assert_eq!((pip_x(4, 0), pip_x(4, 3)), (4.5, 22.5));
    }
}
