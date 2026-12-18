//! The Build page of the original panel (rev/ui.md "Build panel building buttons"): nine 46 x 52 boxes at
//! fixed places, the gold raised frame with the building's dark picture, paler while hovered, sunken with its white
//! picture while a mouse button is held on it. A disabled button shows no frame, only the page's parchment: the "?" over
//! the faint gold picture for a building to discover, nothing for an unknown one; neither reacts to the mouse (ours:
//! the original gives the "?" its generic tooltip). The buttons are `build.rs`'s own tiles (`BuildTile`), so picking, sending in and looking at the next
//! one are the same as on ours.

#[cfg(test)]
use super::build::tiles;
use super::build::{BuildTile, HOVERED_PICTURES, PICTURES, Tile, UNKNOWN_ICON, player_tiles};
use super::frames::FrameSet;
use super::original_panel::{Framed, Held, rect, stretched};
use super::panel_tooltip::HelpText;
use crate::tooltip::IconImages;
use crate::ui_button::Interaction;
use crate::world::CurrentMap;
use bevy::prelude::*;
use game_core::build_book::BuildAvailability;

/// A button's box, 640x480 units.
const BOX: (usize, usize) = (46, 52);
/// The columns' x and the first row's y on screen, and the rows' spacing.
const COLUMNS: [f32; 2] = [3.0, 49.0];
const FIRST_ROW: f32 = 207.0;
const ROW_STEP: f32 = 54.0;
/// Where the page (`original_panel`'s `TabContent`) starts.
const PAGE_TOP: f32 = 206.0;
/// The box's frames: normal (gold, raised), hovered (paler fill) and while a mouse button is held on it (paler,
/// sunken).
const FRAME: usize = 794;
const FRAME_HOVERED: usize = 803;
const FRAME_HELD: usize = 812;
/// The gold pictures of buildings to discover, in the same order as `PICTURES`.
const GOLD_PICTURES: usize = 1037;
/// A button's tooltip (language text), in the panel's order.
const FIRST_HELP: usize = 768;
/// The buttons: the first nine of `build::LAYOUT` (the place right of the camp fire has none).
const BUTTONS: usize = 9;

/// What a button draws over its box: its picture and whether the "?" goes over it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ButtonShows {
    pub enabled: bool,
    pub picture: Option<usize>,
    pub query: bool,
}

/// The button of `tile` (the exe's states: available, discoverable, unknown), `held` while a mouse button is held on
/// it (only an enabled one reacts).
pub fn button_shows(tile: &Tile, held: bool) -> ButtonShows {
    let k = tile.picture();
    let state = match tile {
        Tile::Slot(s) => s.availability,
        Tile::Campfire => BuildAvailability::Available,
        Tile::Empty => BuildAvailability::Hidden,
    };
    match (state, k) {
        (BuildAvailability::Available, Some(k)) => ButtonShows {
            enabled: true,
            picture: Some(if held { HOVERED_PICTURES } else { PICTURES } + k),
            query: false,
        },
        (BuildAvailability::Discoverable, Some(k)) => ButtonShows {
            enabled: false,
            picture: Some(GOLD_PICTURES + k),
            query: true,
        },
        _ => ButtonShows {
            enabled: false,
            picture: None,
            query: false,
        },
    }
}

/// The tooltip of the button in place `i` (`LAYOUT` order): none unless it can be picked.
pub fn help_id(i: usize, tile: &Tile) -> Option<usize> {
    button_shows(tile, false).enabled.then_some(FIRST_HELP + i)
}

/// The box of place `i`, page-relative.
fn place(i: usize) -> (f32, f32) {
    (
        COLUMNS[i % 2],
        FIRST_ROW + ROW_STEP * (i / 2) as f32 - PAGE_TOP,
    )
}

#[derive(Component)]
struct Picture(usize);
#[derive(Component)]
struct QueryMark(usize);

pub struct OriginalBuildPlugin;

impl Plugin for OriginalBuildPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            update_buttons.before(super::original_panel::DrawFrames),
        );
    }
}

/// A button's frames: lighter while hovered, sunk while held; a disabled one's are not drawn at all
/// (`frame_colour`).
fn frames(enabled: bool) -> Framed {
    let normal = FrameSet::nine(FRAME);
    let (hovered, held) = if enabled {
        (FrameSet::nine(FRAME_HOVERED), FrameSet::nine(FRAME_HELD))
    } else {
        (normal, normal)
    };
    Framed::new(BOX.0, BOX.1, normal, hovered, held)
}

/// The tint of a button's frame: none when enabled, else see-through (the original blends a disabled widget's frame
/// away: rev/ui.md "Build panel building buttons").
fn frame_colour(enabled: bool) -> Color {
    if enabled { Color::WHITE } else { Color::NONE }
}

/// Spawns the buttons in the page `c`.
pub fn spawn(c: &mut ChildSpawnerCommands) {
    for i in 0..BUTTONS {
        let (x, y) = place(i);
        c.spawn((
            BuildTile(i),
            crate::ui_button::button(),
            HelpText::default(),
            frames(false),
            Held::default(),
            stretched(Handle::default()),
            rect(x, y, BOX.0 as f32, BOX.1 as f32),
        ))
        .with_children(|b| {
            b.spawn(centring()).with_child((
                Picture(i),
                stretched(Handle::default()),
                Node::default(),
                Visibility::Hidden,
                Pickable::IGNORE,
            ));
            b.spawn(centring()).with_child((
                QueryMark(i),
                stretched(Handle::default()),
                Node::default(),
                Visibility::Hidden,
                Pickable::IGNORE,
            ));
        });
    }
}

/// A layer over the whole box, its picture centred.
fn centring() -> (Node, Pickable) {
    let node = Node {
        position_type: PositionType::Absolute,
        left: px(0),
        right: px(0),
        top: px(0),
        bottom: px(0),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..default()
    };
    (node, Pickable::IGNORE)
}

/// Pixels per sprite pixel in a box `on_screen` big (the screen's width / 640 or height / 480, whichever is smaller),
/// so a picture keeps its own shape and its margin in the box whatever the screen's shape [ours: the original
/// scales by the width only, which fits at 4:3 but overflows a wider screen's flatter boxes].
pub fn picture_scale(on_screen: Vec2) -> f32 {
    (on_screen.x / BOX.0 as f32).min(on_screen.y / BOX.1 as f32)
}

/// `node` showing sprite `index` at its own size times `scale`, centred in the box; hidden for None.
fn show_sprite(
    index: Option<usize>,
    scale: f32,
    image: &mut ImageNode,
    node: &mut Node,
    vis: &mut Visibility,
    icons: &mut IconImages,
    images: &mut Assets<Image>,
) {
    let Some((handle, size)) = index.and_then(|i| icons.sprite(i, images)) else {
        if *vis != Visibility::Hidden {
            *vis = Visibility::Hidden;
        }
        return;
    };
    if *vis != Visibility::Inherited {
        *vis = Visibility::Inherited;
    }
    if image.image != handle {
        image.image = handle;
    }
    let (w, h) = (px(size.x * scale), px(size.y * scale));
    if node.width != w || node.height != h {
        (node.width, node.height) = (w, h);
    }
}

#[allow(clippy::type_complexity)]
fn update_buttons(
    map: Res<CurrentMap>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut buttons: Query<
        (
            &BuildTile,
            &Interaction,
            &mut Framed,
            &mut Held,
            &mut HelpText,
            &mut ImageNode,
            &ComputedNode,
        ),
        (Without<Picture>, Without<QueryMark>),
    >,
    mut pictures: Query<
        (&Picture, &mut ImageNode, &mut Node, &mut Visibility),
        (Without<QueryMark>, Without<BuildTile>),
    >,
    mut queries: Query<
        (&QueryMark, &mut ImageNode, &mut Node, &mut Visibility),
        (Without<Picture>, Without<BuildTile>),
    >,
    mut icons: ResMut<IconImages>,
    mut images: ResMut<Assets<Image>>,
) {
    let all = player_tiles(&map.0);
    let mut shows = [None; BUTTONS];
    let mut scales = [1.0; BUTTONS];
    for (button, interaction, mut framed, mut held, mut help, mut frame, computed) in &mut buttons {
        let Some(tile) = all.get(button.0) else {
            continue;
        };
        let right_held = *interaction != Interaction::None && mouse.pressed(MouseButton::Right);
        let s = button_shows(tile, *interaction == Interaction::Pressed || right_held);
        let want = frames(s.enabled);
        if framed.pressed != want.pressed {
            *framed = want;
        }
        held.set_if_neq(Held(s.enabled && right_held));
        let colour = frame_colour(s.enabled);
        if frame.color != colour {
            frame.color = colour;
        }
        help.set_if_neq(HelpText(help_id(button.0, tile).map(|id| (id, Vec::new()))));
        if let (Some(slot), Some(scale)) = (shows.get_mut(button.0), scales.get_mut(button.0)) {
            *slot = Some(s);
            *scale = picture_scale(computed.size() * computed.inverse_scale_factor());
        }
    }
    for (p, mut image, mut node, mut vis) in &mut pictures {
        let index = shows.get(p.0).copied().flatten().and_then(|s| s.picture);
        show_sprite(
            index,
            scales.get(p.0).copied().unwrap_or(1.0),
            &mut image,
            &mut node,
            &mut vis,
            &mut icons,
            &mut images,
        );
    }
    for (q, mut image, mut node, mut vis) in &mut queries {
        let index = shows
            .get(q.0)
            .copied()
            .flatten()
            .filter(|s| s.query)
            .map(|_| UNKNOWN_ICON);
        show_sprite(
            index,
            scales.get(q.0).copied().unwrap_or(1.0),
            &mut image,
            &mut node,
            &mut vis,
            &mut icons,
            &mut images,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::build_book::{BuildBook, BuildSlot};
    use game_core::building::BuildingKind;

    fn tile(kind: BuildingKind, availability: BuildAvailability) -> Tile {
        Tile::Slot(BuildSlot { kind, availability })
    }

    #[test]
    fn the_boxes_stand_at_the_originals_places() {
        assert_eq!(place(0), (3.0, 1.0));
        assert_eq!(place(3), (49.0, 55.0));
        assert_eq!(
            place(8),
            (3.0, 217.0),
            "the camp fire, alone on the fifth row"
        );
        assert_eq!(
            FIRST_ROW + ROW_STEP * 4.0 + BOX.1 as f32,
            475.0,
            "the last row ends at 475"
        );
    }

    #[test]
    fn a_picture_fits_its_box_on_any_screen() {
        assert_eq!(picture_scale(Vec2::new(46.0, 52.0)), 1.0, "at 640x480");
        assert_eq!(
            picture_scale(Vec2::new(92.0, 110.9)),
            2.0,
            "1280x1024: the width's, as the original"
        );
        let scale = picture_scale(Vec2::new(92.0, 78.0));
        assert_eq!(scale, 1.5, "1280x720: the height's");
        assert!(47.0 * scale < 78.0, "the tallest picture inside a 16:9 box");
    }

    #[test]
    fn a_button_per_state() {
        let temple = |a| tile(BuildingKind::Temple, a);
        assert_eq!(
            button_shows(&temple(BuildAvailability::Available), false),
            ButtonShows {
                enabled: true,
                picture: Some(1032),
                query: false
            }
        );
        assert_eq!(
            button_shows(&temple(BuildAvailability::Available), true).picture,
            Some(1050),
            "white while held"
        );
        assert_eq!(
            button_shows(&temple(BuildAvailability::Discoverable), true),
            ButtonShows {
                enabled: false,
                picture: Some(1041),
                query: true
            },
            "the \"?\" over the gold picture, held or not"
        );
        assert_eq!(
            button_shows(&temple(BuildAvailability::Hidden), false),
            ButtonShows {
                enabled: false,
                picture: None,
                query: false
            },
            "an empty box"
        );
        assert_eq!(button_shows(&Tile::Campfire, false).picture, Some(1036));
        assert_eq!(button_shows(&Tile::Empty, false).picture, None);
    }

    #[test]
    fn only_an_enabled_button_follows_the_mouse() {
        assert_eq!(
            (
                frames(true).normal.tl,
                frames(true).hovered.tl,
                frames(true).pressed.tl
            ),
            (794, 803, 812)
        );
        assert_eq!(
            (frames(false).hovered.tl, frames(false).pressed.tl),
            (794, 794)
        );
        assert_eq!(
            (frame_colour(true), frame_colour(false)),
            (Color::WHITE, Color::NONE),
            "a disabled one shows no frame"
        );
    }

    #[test]
    fn the_tooltips_follow_the_panel_order() {
        let all = tiles(&BuildBook::all(BuildAvailability::Available));
        let ids: Vec<Option<usize>> = all
            .iter()
            .take(BUTTONS)
            .enumerate()
            .map(|(i, t)| help_id(i, t))
            .collect();
        assert_eq!(ids, (768..=776).map(Some).collect::<Vec<_>>());
        assert_eq!(
            help_id(
                3,
                &tile(BuildingKind::Temple, BuildAvailability::Discoverable)
            ),
            None
        );
        assert_eq!(
            help_id(3, &tile(BuildingKind::Temple, BuildAvailability::Hidden)),
            None
        );
    }
}
