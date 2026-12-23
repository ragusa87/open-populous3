//! The original's side panel, drawn with the original files (rev/ui.md "Side panel: layout, spell tiles,
//! followers row, tooltips"): `hfx0-0.dat` pieces placed in 640x480 units, both axes scaled by the window's
//! height / 480, so the panel keeps its 4:3 shapes on any window, 100 / 480 of its height wide [ours: the original
//! scales x by the width, which only matches at 4:3]. Without the original files `panel.rs` draws ours instead.
//! The minimap inside its round window is `minimap.rs`.

use super::frames::FrameSet;
use super::panel::{ShamanPreview, TabButton, TabContent};
use super::panel_tooltip::{HelpArg, HelpText};
use crate::tooltip::IconImages;
use crate::ui_button::Interaction;
use crate::units::spy::{disguise_orders, other_tribes};
use crate::units::{GameSchedule, PLAYER, selection::Selection};
use crate::world::CurrentMap;
use bevy::prelude::*;
use game_core::tribes::TribeId;
use game_core::unit::Action;

/// Width and height of the original's layout, in its own units.
const LAYOUT: Vec2 = Vec2::new(640.0, 480.0);

/// A node at (`x`, `y`), `w` x `h` in 640x480 units, placed in its parent.
pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: ux(x),
        top: uy(y),
        width: ux(w),
        height: uy(h),
        ..default()
    }
}

/// `x` units of the layout, scaled as `uy` (by the window's height) so its boxes keep their shape.
pub fn ux(x: f32) -> Val {
    Val::Vh(x * 100.0 / LAYOUT.y)
}

/// `y` units of the 480-high layout, as a share of the window's height.
pub fn uy(y: f32) -> Val {
    Val::Vh(y * 100.0 / LAYOUT.y)
}

/// A widget's frame for each look: normal, hovered, pressed, and `held` while `Held` (the pressed one unless set).
#[derive(Component, Clone, Copy)]
pub struct Framed {
    pub size: (usize, usize),
    pub normal: FrameSet,
    pub hovered: FrameSet,
    pub pressed: FrameSet,
    pub held: FrameSet,
}

impl Framed {
    pub fn new(w: usize, h: usize, normal: FrameSet, hovered: FrameSet, pressed: FrameSet) -> Self {
        Framed {
            size: (w, h),
            normal,
            hovered,
            pressed,
            held: pressed,
        }
    }

    /// The same with its own look while `Held`.
    pub fn with_held(self, held: FrameSet) -> Self {
        Framed { held, ..self }
    }

    /// The frame to draw: `held` while `Held`, pressed while a button is held on it, hovered while hovered, else
    /// normal.
    pub fn pick(&self, interaction: Interaction, held: bool) -> FrameSet {
        match (interaction, held) {
            (_, true) => self.held,
            (Interaction::Pressed, false) => self.pressed,
            (Interaction::Hovered, false) => self.hovered,
            (Interaction::None, false) => self.normal,
        }
    }
}

/// Drawn pressed whatever the mouse does (the open tab).
#[derive(Component, Default, Clone, Copy, PartialEq, Eq)]
pub struct Held(pub bool);

/// A small 9-slice button set: normal, hovered, pressed (the "?" button, the followers row).
pub const SMALL_BUTTON: [usize; 3] = [1005, 1014, 996];
/// The tabs' bodies: closed, hovered or a mouse button held on it, open.
const TAB_BODY: [usize; 3] = [740, 749, 758];
/// The Commandee toggle's frames: off, hovered or a mouse button held on it, on [guess: hovering an on toggle
/// draws the hovered frame].
const TOGGLE: [usize; 3] = [767, 776, 785];
/// The shaman box's frames: normal, hovered.
const SHAMAN_BOX: [usize; 2] = [713, 722];
/// The thin frame round the shaman's life bar and the mana bar.
const THIN: FrameSet = FrameSet::hollow(1014);
/// The minimap's round rock window.
const MINIMAP: FrameSet = FrameSet::hollow(690);
/// The page under the tabs: frame and tiled parchment, open at the bottom.
const PAGE: FrameSet = FrameSet::open_bottom(707);
/// The backing of the info and followers rows: open-bottom pieces with their own bottom edge (BL, BR, B).
const BACKING: FrameSet = FrameSet {
    bl: Some(559),
    br: Some(560),
    b: Some(562),
    ..FrameSet::open_bottom(701)
};
/// The first of a tribe colour button's pieces: blue, red, yellow, green, 27 apart (+9 hovered, +18 pressed).
const COLOUR_BUTTON: usize = 879;
/// The tabs' icons in the panel's order (build, spells, followers), +1 while a mouse button is held on the tab.
const TAB_ICONS: [usize; 3] = [676, 678, 680];
/// Our tab (`panel::TABS`) under each of the original's, left to right: Build, Spells, Followers (our Stats).
const TAB_ORDER: [usize; 3] = [1, 0, 2];
/// The closed tab's frame behind the tabs, filling their gaps: under the backing, which hides its see-through
/// bottom rows.
const TAB_GAPS: (f32, f32, usize, usize) = (0.0, 90.0, 100, 23);
/// The palette colour under the tabs' see-through edges, between the minimap and the backing: the tab frame's
/// outer line.
const TAB_GROUND: usize = 150;
/// The tabs' tooltips (language texts) in the panel's order.
const TAB_HELP: [usize; 3] = [754, 755, 756];

/// The Followers page's margin inside the page's frame (its sides are 4 units wide, its top 4 high).
const PAGE_PADDING: UiRect = UiRect {
    left: Val::Vh(5.0 * 100.0 / 480.0),
    right: Val::Vh(5.0 * 100.0 / 480.0),
    top: Val::Vh(2.0 * 100.0 / 480.0),
    bottom: Val::Px(0.0),
};

/// The "?" glyph (its 2x version, 106, drawn at the size of 105).
const QUERY_GLYPH: usize = 106;
/// The Commandee toggle's icon, off (the globe in the large square) and on (the small square), +1 while a mouse
/// button is held on it.
const TOGGLE_ICONS: [usize; 2] = [875, 877];
/// The shaman box's fill inside its frame: inset left and top, right and bottom, in layout units.
const SHAMAN_FILL_INSET: (f32, f32) = (2.0, 3.0);

/// A 9-slice set of three looks.
fn framed(w: usize, h: usize, sets: [usize; 3]) -> Framed {
    Framed::new(
        w,
        h,
        FrameSet::nine(sets[0]),
        FrameSet::nine(sets[1]),
        FrameSet::nine(sets[2]),
    )
}

/// The colour button of `tribe`, its three looks.
fn colour_button(tribe: TribeId) -> Framed {
    let normal = FrameSet::nine(COLOUR_BUTTON + 27 * tribe.as_usize());
    Framed::new(20, 11, normal, normal.shifted(9), normal.shifted(18))
}

/// A tribe's name for the tooltips: ours, capitalised (the original's own tribe names are not looked up).
fn tribe_word(tribe: TribeId) -> String {
    let name = tribe.to_string();
    let mut c = name.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// The y of the colour button for each of the other tribes, in index order.
const COLOUR_ROWS: [f32; 3] = [114.0, 126.0, 138.0];

/// The Commandee toggle: on, the followers row counts only the player's people near the camera.
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq)]
pub struct Commandee(pub bool);

#[derive(Component)]
struct ToggleButton;
#[derive(Component)]
struct ToggleIcon;
#[derive(Component)]
struct TabIcon(usize);
#[derive(Component)]
struct LifeFill;
#[derive(Component)]
struct LifeTrack;
/// The mana bar's lines, the (width, fill point, flashing) its image was made for.
#[derive(Component, Default)]
struct ManaLines(Option<(usize, usize, bool)>);
#[derive(Component)]
struct ShamanFill;
#[derive(Component)]
struct ColourButton(TribeId);

/// Where the framed widgets get their look for the frame: systems setting `Framed` or `Held` run before it.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct DrawFrames;

pub struct OriginalPanelPlugin;

impl Plugin for OriginalPanelPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Commandee>().add_systems(
            Update,
            (
                (toggle_click, colour_clicks).in_set(crate::menu::Gameplay),
                (
                    open_tab_held,
                    tab_icons,
                    toggle_look,
                    life_bar,
                    mana_bar,
                    shaman_fill,
                    show_colour_buttons,
                )
                    .before(DrawFrames),
                draw_frames.in_set(DrawFrames),
            ),
        );
    }
}

/// `image` stretched over its node, whatever its own proportions (the layout scales x and y apart).
pub fn stretched(image: Handle<Image>) -> ImageNode {
    ImageNode {
        image,
        image_mode: bevy::ui::widget::NodeImageMode::Stretch,
        ..default()
    }
}

/// A fixed frame: `set` over `w` x `h` units, whatever the mouse does.
fn piece(set: FrameSet, (x, y, w, h): (f32, f32, usize, usize)) -> impl Bundle {
    (
        Framed::new(w, h, set, set, set),
        stretched(Handle::default()),
        rect(x, y, w as f32, h as f32),
    )
}

/// A sprite of `hfx0-0.dat` at (`x`, `y`) in its parent, `w` x `h` units.
pub fn sprite(
    icons: &mut IconImages,
    images: &mut Assets<Image>,
    index: usize,
    (x, y, w, h): (f32, f32, f32, f32),
) -> impl Bundle {
    let image = icons.sprite(index, images).map(|s| s.0).unwrap_or_default();
    (stretched(image), rect(x, y, w, h), Pickable::IGNORE)
}

/// Spawns the original panel; `TabContent` nodes for the pages, `ShamanPreview` for `shaman.rs`.
pub fn spawn(commands: &mut Commands, icons: &mut IconImages, images: &mut Assets<Image>) {
    let root = Node {
        position_type: PositionType::Absolute,
        left: px(0),
        top: px(0),
        width: ux(100.0),
        height: uy(LAYOUT.y),
        ..default()
    };
    commands.spawn(root).with_children(|p| {
        let under = icons.palette_color(TAB_GROUND).unwrap_or(Color::BLACK);
        let black = icons
            .nearest_color(super::panel_fills::UI_BLACK)
            .unwrap_or(Color::BLACK);
        let white = icons
            .nearest_color(super::panel_fills::UI_WHITE)
            .unwrap_or(Color::WHITE);
        p.spawn((
            rect(0.0, 96.0, 100.0, 14.0),
            BackgroundColor(under),
            Pickable::IGNORE,
        ));
        p.spawn(piece(FrameSet::nine(TAB_BODY[0]), TAB_GAPS));
        p.spawn(piece(BACKING, (0.0, 110.0, 100, 64)));
        p.spawn(piece(BACKING, (0.0, 149.0, 100, 64)));
        p.spawn(piece(PAGE, (0.0, 204.0, 100, 277)));
        spawn_globe(p, icons, images);
        for (k, &tab) in TAB_ORDER.iter().enumerate() {
            let x = 32.0 * k as f32;
            p.spawn((
                TabButton(tab),
                crate::ui_button::button(),
                framed(34, 27, [TAB_BODY[0], TAB_BODY[1], TAB_BODY[1]])
                    .with_held(FrameSet::nine(TAB_BODY[2])),
                Held::default(),
                HelpText::of(TAB_HELP[k]),
                stretched(Handle::default()),
                rect(x, 86.0, 34.0, 27.0),
            ))
            .with_child((
                TabIcon(TAB_ICONS[k]),
                sprite(icons, images, TAB_ICONS[k], (5.0, 6.0, 24.0, 16.0)),
            ));
        }
        p.spawn((
            ToggleButton,
            crate::ui_button::button(),
            HelpText::of(758),
            framed(24, 18, [TOGGLE[0], TOGGLE[1], TOGGLE[1]]),
            stretched(Handle::default()),
            rect(6.0, 122.0, 24.0, 18.0),
        ))
        .with_child((
            ToggleIcon,
            sprite(icons, images, TOGGLE_ICONS[0], (2.5, 1.0, 19.0, 16.0)),
        ));
        p.spawn((
            ShamanPreview,
            super::shaman::CompactPreview,
            crate::ui_button::button(),
            HelpText::of(759),
            Framed::new(
                30,
                35,
                FrameSet::nine(SHAMAN_BOX[0]),
                FrameSet::nine(SHAMAN_BOX[1]),
                FrameSet::nine(SHAMAN_BOX[1]),
            ),
            stretched(Handle::default()),
            Node {
                overflow: Overflow::clip(),
                ..rect(33.0, 114.0, 30.0, 35.0)
            },
        ))
        .with_child((
            ShamanFill,
            Node {
                position_type: PositionType::Absolute,
                left: ux(SHAMAN_FILL_INSET.0),
                top: uy(SHAMAN_FILL_INSET.0),
                right: ux(SHAMAN_FILL_INSET.1),
                bottom: uy(SHAMAN_FILL_INSET.1),
                ..default()
            },
            ZIndex(-1),
            BackgroundColor(black),
            Pickable::IGNORE,
        ));
        p.spawn((
            crate::ui_button::button(),
            crate::encyclopaedia::QueryButton { asks: true },
            HelpText::of(965),
            framed(13, 12, SMALL_BUTTON),
            stretched(Handle::default()),
            rect(64.0, 114.0, 13.0, 12.0),
        ))
        .with_child(sprite(icons, images, QUERY_GLYPH, (4.5, 3.0, 4.0, 6.0)));
        p.spawn((
            piece(THIN, (64.0, 126.0, 10, 22)),
            Interaction::default(),
            HelpText::of(968),
        ))
        .with_children(|b| {
            b.spawn((LifeTrack, bar_track(), BackgroundColor(black)))
                .with_child((
                    LifeFill,
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(0),
                        right: px(0),
                        bottom: px(0),
                        height: percent(0),
                        ..default()
                    },
                    BackgroundColor(white),
                ));
        });
        for tribe in TribeId::ALL.into_iter().filter(|&t| t != PLAYER) {
            p.spawn((
                ColourButton(tribe),
                crate::ui_button::button(),
                HelpText(Some((952, vec![HelpArg::Word(tribe_word(tribe))]))),
                colour_button(tribe),
                stretched(Handle::default()),
                rect(78.0, 0.0, 20.0, 11.0),
            ));
        }
        super::original_followers::spawn(p, icons, images);
        p.spawn((
            piece(THIN, (4.0, 190.0, 92, 13)),
            Interaction::default(),
            HelpText::of(966),
        ))
        .with_child((
            ManaLines::default(),
            bar_track(),
            stretched(Handle::default()),
        ));
        for i in 0..super::TABS.len() {
            let page = rect(0.0, 206.0, 100.0, 272.0);
            let padding = if i == super::panel::SPELLS_TAB || i == super::build::BUILD_TAB {
                UiRect::ZERO
            } else {
                PAGE_PADDING
            };
            p.spawn((
                TabContent(i),
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(6),
                    padding,
                    ..page
                },
            ));
        }
    });
}

/// The rock ring's outer left columns the sides are filled with (the right one mirrored: the ring's right edge has
/// see-through pixels), its full height, all rock outside the hole.
const ROCK_PATCH: (usize, usize) = (4, 96);
/// The size each side's rock fill is made at, stretched over what is left.
const ROCK_SIDE: (usize, usize) = (16, super::minimap::WINDOW.1);

/// `out` pixels (RGBA) tiled from the `patch` rectangle at `at` of a `w`-wide image, every other copy mirrored so
/// the copies meet without a seam.
pub fn mirror_tile(
    px: &[u8],
    w: usize,
    at: (usize, usize),
    (pw, ph): (usize, usize),
    (ow, oh): (usize, usize),
) -> Vec<u8> {
    let fold = |i: usize, n: usize| {
        if (i / n).is_multiple_of(2) {
            i % n
        } else {
            n - 1 - i % n
        }
    };
    let mut out = Vec::with_capacity(ow * oh * 4);
    for y in 0..oh {
        for x in 0..ow {
            let i = ((at.1 + fold(y, ph)) * w + at.0 + fold(x, pw)) * 4;
            out.extend_from_slice(&px[i..i + 4]);
        }
    }
    out
}

/// The minimap's strip: the globe (black ground, map, rock ring) kept in its own proportions so it stays round,
/// centred, the rock ring's side pieces stretched over what the panel's width leaves on each side.
fn spawn_globe(p: &mut ChildSpawnerCommands, icons: &mut IconImages, images: &mut Assets<Image>) {
    let (w, h) = super::minimap::WINDOW;
    let ring = icons.frame(MINIMAP, w, h, images).unwrap_or_default();
    let ring_px = images
        .get(&ring)
        .and_then(|i| i.data.clone())
        .unwrap_or_default();
    let fill = if ring_px.is_empty() {
        vec![0; ROCK_SIDE.0 * h * 4]
    } else {
        mirror_tile(&ring_px, w, (0, 0), ROCK_PATCH, ROCK_SIDE)
    };
    let mut side = |px: Vec<u8>, flip_x: bool| {
        let image = ImageNode {
            flip_x,
            ..stretched(images.add(crate::tooltip::pixel_image(ROCK_SIDE.0, ROCK_SIDE.1, px)))
        };
        (
            Node {
                flex_grow: 1.0,
                height: percent(100),
                ..default()
            },
            image,
            Pickable::IGNORE,
        )
    };
    let (left, right) = (side(fill.clone(), false), side(fill, true));
    let ring = stretched(ring);
    p.spawn(Node {
        flex_direction: FlexDirection::Row,
        justify_content: JustifyContent::Center,
        ..rect(0.0, 0.0, w as f32, h as f32)
    })
    .with_children(|strip| {
        strip.spawn(left);
        strip
            .spawn((
                Node {
                    height: percent(100),
                    max_width: percent(100),
                    aspect_ratio: Some(w as f32 / h as f32),
                    flex_shrink: 0.0,
                    ..default()
                },
                BackgroundColor(Color::srgb(0.02, 0.02, 0.03)),
            ))
            .with_children(|globe| {
                globe.spawn(super::minimap::spawn(images));
                globe.spawn((
                    super::minimap::MinimapWindow,
                    ring,
                    super::minimap::full(),
                    Interaction::default(),
                    bevy::ui::RelativeCursorPosition::default(),
                    HelpText::of(753),
                ));
            });
        strip.spawn(right);
    });
}

/// The pixel size a frame is composed at: its node's on screen, so its pieces keep their native pixel size and only
/// the spans between them grow (rev/ui.md "Panel size and screen resolution"); its 640x480 size until
/// laid out.
pub fn frame_pixels(on_screen: Vec2, units: (usize, usize)) -> (usize, usize) {
    let px = on_screen.round();
    if px.x < 1.0 || px.y < 1.0 {
        units
    } else {
        (px.x as usize, px.y as usize)
    }
}

/// Every framed widget drawn in the look its mouse state (and `Held`) asks for, at its size on screen.
fn draw_frames(
    mut icons: ResMut<IconImages>,
    mut images: ResMut<Assets<Image>>,
    mut q: Query<(
        &Framed,
        Option<&Interaction>,
        Option<&Held>,
        &ComputedNode,
        &mut ImageNode,
    )>,
) {
    for (framed, interaction, held, computed, mut node) in &mut q {
        let set = framed.pick(
            interaction.copied().unwrap_or_default(),
            held.is_some_and(|h| h.0),
        );
        let (w, h) = frame_pixels(computed.size(), framed.size);
        if let Some(image) = icons
            .frame(set, w, h, &mut images)
            .filter(|i| node.image != *i)
        {
            node.image = image;
        }
    }
}

fn open_tab_held(active: Res<super::ActiveTab>, mut tabs: Query<(&TabButton, &mut Held)>) {
    for (tab, mut held) in &mut tabs {
        held.set_if_neq(Held(tab.0 == active.0));
    }
}

/// A tab's icon lit (+1) only while a mouse button is held on it: the open tab keeps the plain one.
fn tab_icons(
    tabs: Query<(&TabButton, &Interaction, &Children)>,
    mut glyphs: Query<(&TabIcon, &mut ImageNode)>,
    mut icons: ResMut<IconImages>,
    mut images: ResMut<Assets<Image>>,
) {
    for (_, interaction, children) in &tabs {
        let lit = *interaction == Interaction::Pressed;
        for &child in children {
            if let Ok((icon, mut node)) = glyphs.get_mut(child)
                && let Some((image, _)) = icons
                    .sprite(icon.0 + usize::from(lit), &mut images)
                    .filter(|(i, _)| node.image != *i)
            {
                node.image = image;
            }
        }
    }
}

fn toggle_click(
    q: Query<&Interaction, (Changed<Interaction>, With<ToggleButton>)>,
    mut on: ResMut<Commandee>,
) {
    if q.iter().any(|i| *i == Interaction::Pressed) {
        on.0 = !on.0;
    }
}

/// The Commandee toggle's icon (`toggle_icon`) and its frame: off 767 (776 hovered or held), on 785.
fn toggle_look(
    on: Res<Commandee>,
    mut buttons: Query<(&Interaction, &mut Framed), With<ToggleButton>>,
    mut q: Query<&mut ImageNode, With<ToggleIcon>>,
    mut icons: ResMut<IconImages>,
    mut images: ResMut<Assets<Image>>,
) {
    let mut pressed = false;
    for (interaction, mut framed) in &mut buttons {
        pressed |= *interaction == Interaction::Pressed;
        let normal = FrameSet::nine(TOGGLE[if on.0 { 2 } else { 0 }]);
        if framed.normal != normal {
            framed.normal = normal;
            let lit = FrameSet::nine(TOGGLE[if on.0 { 2 } else { 1 }]);
            (framed.hovered, framed.pressed) = (lit, lit);
        }
    }
    let Some((image, _)) = icons.sprite(toggle_icon(on.0, pressed), &mut images) else {
        return;
    };
    for mut node in &mut q {
        if node.image != image {
            node.image = image.clone();
        }
    }
}

/// The Commandee toggle's icon: off or on, +1 while a mouse button is held on it.
fn toggle_icon(on: bool, pressed: bool) -> usize {
    TOGGLE_ICONS[usize::from(on)] + usize::from(pressed)
}

/// Where a bar's fill runs inside its thin frame: 2 units in from each side, so a full bar stops at the frame.
fn bar_track() -> (Node, Pickable) {
    (
        Node {
            position_type: PositionType::Absolute,
            left: ux(2.0),
            right: ux(2.0),
            top: uy(2.0),
            bottom: uy(2.0),
            ..default()
        },
        Pickable::IGNORE,
    )
}

/// The shaman's life as a vertical white bar over black, from the bottom; all black without a shaman.
fn life_bar(map: Res<CurrentMap>, mut q: Query<&mut Node, With<LifeFill>>) {
    let share = map.0.shaman_of(PLAYER).map_or(0.0, |u| {
        super::panel_fills::life_share(u.health.current() as u32, u.health.max() as u32)
    });
    for mut node in &mut q {
        let height = percent(share * 100.0);
        if node.height != height {
            node.height = height;
        }
    }
}

/// The mana bar's 1 px lines (`panel_fills::mana_row`) at its width on screen, remade when the fill point moves
/// or the flash of wasted mana blinks.
fn mana_bar(
    map: Res<CurrentMap>,
    frame: Res<bevy::diagnostic::FrameCount>,
    icons: Res<IconImages>,
    mut images: ResMut<Assets<Image>>,
    mut q: Query<(&mut ManaLines, &ComputedNode, &mut ImageNode)>,
) {
    let Some(palette) = icons.palette() else {
        return;
    };
    let pool = &map.0.tribe_state[PLAYER.as_usize()].mana;
    let fraction = pool.advisor_fraction();
    let flash = super::panel_fills::mana_flashes(pool.wasted, frame.0);
    for (mut made, computed, mut node) in &mut q {
        let width = computed.size().x.round().max(1.0) as usize;
        let key = (
            width,
            (width as f32 * fraction.clamp(0.0, 1.0)) as usize,
            flash,
        );
        if made.0 == Some(key) {
            continue;
        }
        made.0 = Some(key);
        let row = super::panel_fills::mana_row(palette, width, fraction, flash);
        node.image = images.add(crate::tooltip::pixel_image(width, 1, row));
    }
}

/// The shaman box's fill: black, white while a mouse button is held on the box, blinking red while she fights.
fn shaman_fill(
    map: Res<CurrentMap>,
    frame: Res<bevy::diagnostic::FrameCount>,
    icons: Res<IconImages>,
    boxes: Query<(&Interaction, &Children), With<super::shaman::CompactPreview>>,
    mut fills: Query<&mut BackgroundColor, With<ShamanFill>>,
) {
    let fights = map.0.shaman_of(PLAYER).is_some_and(|u| {
        let fighting = matches!(u.action, Action::Challenge { .. } | Action::Melee { .. });
        let lost = u.health.max().saturating_sub(u.health.current());
        super::panel_fills::fight_blinks(fighting, lost as u32, frame.0)
    });
    for (interaction, children) in &boxes {
        let rgb = if fights {
            super::panel_fills::FIGHT_RED
        } else if *interaction == Interaction::Pressed {
            super::panel_fills::UI_WHITE
        } else {
            super::panel_fills::UI_BLACK
        };
        let Some(color) = icons.nearest_color(rgb) else {
            continue;
        };
        for &child in children {
            if let Ok(mut bg) = fills.get_mut(child) {
                bg.set_if_neq(BackgroundColor(color));
            }
        }
    }
}

/// The row of each colour button shown: the other tribes in play, in index order; None for a tribe not in play.
pub fn colour_rows(in_play: &[TribeId], player: TribeId) -> Vec<(TribeId, Option<f32>)> {
    let mut row = 0;
    TribeId::ALL
        .into_iter()
        .filter(|&t| t != player)
        .map(|t| {
            let y = in_play.contains(&t).then(|| COLOUR_ROWS[row]);
            row += usize::from(y.is_some());
            (t, y)
        })
        .collect()
}

fn show_colour_buttons(map: Res<CurrentMap>, mut q: Query<(&ColourButton, &mut Node)>) {
    let rows = colour_rows(&other_tribes(&map.0, PLAYER), PLAYER);
    for (button, mut node) in &mut q {
        let y = rows
            .iter()
            .find(|(t, _)| *t == button.0)
            .and_then(|(_, y)| *y);
        let display = if y.is_some() {
            Display::Flex
        } else {
            Display::None
        };
        let top = uy(y.unwrap_or(0.0));
        if node.display != display || node.top != top {
            (node.display, node.top) = (display, top);
        }
    }
}

/// A click on a colour button disguises the selected spies as that tribe.
fn colour_clicks(
    q: Query<(&Interaction, &ColourButton), Changed<Interaction>>,
    map: Res<CurrentMap>,
    selection: Res<Selection>,
    mut schedule: ResMut<GameSchedule>,
) {
    for (i, button) in &q {
        if *i == Interaction::Pressed {
            for c in disguise_orders(&map.0, PLAYER, &selection.units, button.0) {
                schedule.issue(c);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_follows_the_mouse_and_the_held_flag() {
        let f = framed(10, 10, [1, 20, 40]);
        assert_eq!(f.pick(Interaction::None, false).tl, 1);
        assert_eq!(f.pick(Interaction::Hovered, false).tl, 20);
        assert_eq!(f.pick(Interaction::Pressed, false).tl, 40);
        assert_eq!(f.pick(Interaction::None, true).tl, 40, "the open tab");
        let tab = f.with_held(FrameSet::nine(60));
        assert_eq!(tab.pick(Interaction::Pressed, false).tl, 40);
        assert_eq!(tab.pick(Interaction::Hovered, true).tl, 60);
    }

    #[test]
    fn the_commandee_icon_is_the_large_square_off_the_small_one_on() {
        assert_eq!(toggle_icon(false, false), 875);
        assert_eq!(toggle_icon(false, true), 876);
        assert_eq!(toggle_icon(true, false), 877);
        assert_eq!(toggle_icon(true, true), 878);
    }

    #[test]
    fn a_frame_is_composed_at_its_size_on_screen() {
        assert_eq!(frame_pixels(Vec2::new(92.0, 77.6), (46, 52)), (92, 78));
        assert_eq!(
            frame_pixels(Vec2::ZERO, (46, 52)),
            (46, 52),
            "not laid out yet"
        );
    }

    #[test]
    fn colour_buttons_stand_for_the_other_tribes_in_play_in_order() {
        let rows = colour_rows(&[TribeId::Red, TribeId::Green], TribeId::Blue);
        assert_eq!(
            rows,
            vec![
                (TribeId::Red, Some(114.0)),
                (TribeId::Yellow, None),
                (TribeId::Green, Some(126.0))
            ]
        );
        assert_eq!(colour_button(TribeId::Red).normal.tl, 906);
        assert_eq!(colour_button(TribeId::Green).pressed.tl, 978);
    }

    #[test]
    fn rock_fill_mirrors_its_patch() {
        let px: Vec<u8> = (0..3 * 2).flat_map(|i| [i as u8, 0, 0, 255]).collect();
        let out = mirror_tile(&px, 3, (1, 0), (2, 2), (5, 3));
        let reds: Vec<u8> = out.chunks(4).map(|p| p[0]).collect();
        assert_eq!(reds, [1, 2, 2, 1, 1, 4, 5, 5, 4, 4, 4, 5, 5, 4, 4]);
    }

    #[test]
    fn the_tabs_are_build_spells_followers() {
        assert_eq!(
            TAB_ORDER.map(|t| super::super::TABS[t]),
            ["Build", "Spells", "Stats"]
        );
    }
}
