//! Spells tab: a grid of tiles mirroring the player's `SpellBook`.
//! Tile states: empty (hidden), "?" (discoverable), amber with a gift mark and its uses left (provided), blue
//! with charge pips + recharge bar (known), marked "free" (unlimited, sandbox). The colour says what kind of
//! spell it is; dimmed, that it has no charge to cast. Click selects (not a "?"),
//! right click pauses / resumes a known spell's recharge (it then takes no mana).
//! Spells cast on a spot (`ground_spell`, Teleport) are aimed with the mouse: the cursor shows the
//! spell, grayed where it cannot apply; left click casts and puts the spell away (back to the arrow
//! and the units' selection), right click puts it away without casting. Whatever the cursor has
//! highlit (a unit, vehicle, wood pile, tree, building or totem — `hover.rs`) is aimed at its own
//! position rather than the raw ground point under the mouse (`units::selection::hovered_aim_point`),
//! read fresh every frame right up to the click: a moving target is not tracked afterwards, only
//! wherever it stood the moment the cast landed. The other spells are cast with C (demo: uses a
//! charge, the shaman jumps).

use super::panel::{ICON_OVER_WORLD, TabContent};
use super::style::{self, CREAM, EDGE, EDGE_LIGHT, GOLD, SLATE_DARK, shade};
use crate::audio::{PlaySound, SoundCue};
use crate::camera::{CameraRig, CurveParamsRes, GameCamera};
use crate::grounded::pick_ground;
use crate::ui_button::Interaction;
use crate::units::{PLAYER, world_units};
use crate::virtual_cursor::CursorLook;
use crate::world::{CurrentMap, LevelList};
use bevy::prelude::*;
use game_core::command::Command;
use game_core::map::GameMap;
use game_core::spell::Spell;
use game_core::spell_book::{Availability, MAX_CHARGES, SpellBook, SpellKind, SpellSlot};
use std::collections::HashMap;

#[derive(Resource, Default)]
pub struct SelectedSpell(pub Option<SpellKind>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileStyle {
    /// Not in this level: a faint empty slot.
    Empty,
    /// To discover: "?".
    Unknown,
    /// A gift (uses found on the map, no recharge): amber, with a gift mark.
    Gift,
    /// The tribe's own spell, recharging with mana or free: blue.
    Learnt,
}

/// One of a tile's charge dots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dot {
    /// A charge ready to cast: blue.
    Loaded,
    /// A gifted use: amber.
    Gift,
    /// Room for a charge, empty: a hollow.
    Empty,
}

/// A small picture in the tile's corner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Gift,
    /// Its recharge is paused.
    Paused,
}

impl Mark {
    const ALL: [Mark; 2] = [Mark::Gift, Mark::Paused];

    /// Under `assets/`.
    fn asset(self) -> &'static str {
        match self {
            Mark::Gift => "icons/marks/gift.png",
            Mark::Paused => "icons/marks/paused.png",
        }
    }
}

/// Everything a tile shows, derived from a slot. Pure, so it is unit-tested.
#[derive(Clone, Debug, PartialEq)]
pub struct TileView {
    pub style: TileStyle,
    pub label: &'static str,
    /// It can be cast now: false for a known spell without a charge.
    pub ready: bool,
    /// Its charge dots, left to right: as many as the spell holds.
    pub dots: Vec<Dot>,
    /// The charge on its way: mana given and the cost of a charge (the bar's fill and finer layer).
    pub progress: Option<(u32, u32)>,
    pub badge: Option<&'static str>,
    pub mark: Option<Mark>,
}

/// A dot per charge of `charges`, the `gifted` ones first (used first), the rest of `room` hollow (at most
/// `MAX_CHARGES` in all).
fn dots(gifted: u8, charges: u8, room: u8) -> Vec<Dot> {
    let room = room.max(charges).min(MAX_CHARGES);
    (0..room)
        .map(|n| match n {
            n if n >= charges => Dot::Empty,
            n if n < gifted => Dot::Gift,
            _ => Dot::Loaded,
        })
        .collect()
}

impl TileView {
    /// Known, but without a charge to cast.
    pub fn dimmed(&self) -> bool {
        self.style == TileStyle::Learnt && !self.ready
    }
}

pub fn tile_view(slot: &SpellSlot) -> TileView {
    let label = short_label(slot.kind);
    let room = slot.stats.max_charges;
    let base = TileView {
        style: TileStyle::Empty,
        label: "",
        ready: slot.can_cast(),
        dots: Vec::new(),
        progress: None,
        badge: None,
        mark: None,
    };
    match slot.availability {
        Availability::Hidden => base,
        Availability::Discoverable => TileView {
            style: TileStyle::Unknown,
            label: "?",
            ..base
        },
        Availability::Provided { shots } => TileView {
            style: TileStyle::Gift,
            label,
            dots: dots(shots, shots, room),
            mark: Some(Mark::Gift),
            ..base
        },
        Availability::Unlimited => TileView {
            style: TileStyle::Learnt,
            label,
            dots: dots(0, room, room),
            badge: Some("free"),
            ..base
        },
        Availability::Known => TileView {
            style: TileStyle::Learnt,
            label,
            dots: dots(slot.gifted, slot.charges, room),
            progress: slot
                .is_recharging()
                .then_some((slot.recharge, slot.stats.cost)),
            mark: slot.paused.then_some(Mark::Paused),
            ..base
        },
    }
}

/// One-line explanation shown under the grid for the hovered/selected spell.
pub fn describe(slot: &SpellSlot) -> String {
    let name = slot.kind.name();
    match slot.availability {
        Availability::Hidden => String::new(),
        Availability::Discoverable => {
            "Unknown spell\nDiscover it (worship a totem) to use it.".into()
        }
        Availability::Provided { shots } => {
            format!(
                "{name}\nProvided: {shots} use{} left, no recharge.",
                if shots == 1 { "" } else { "s" }
            )
        }
        Availability::Unlimited => format!("{name}\nUnlimited uses."),
        Availability::Known => {
            let max = slot.stats.max_charges;
            let percent = 100.0 * slot.recharge as f32 / slot.stats.cost as f32;
            let state = match (slot.paused, slot.is_recharging()) {
                (true, _) => format!("paused at {percent:.0}% (right click to resume)"),
                (false, true) => format!("recharging {percent:.0}% (right click to pause)"),
                (false, false) => "full".into(),
            };
            format!(
                "{name}\n{}/{max} charges, {state}. Cost {} mana.",
                slot.charges, slot.stats.cost
            )
        }
    }
}

pub fn short_label(kind: SpellKind) -> &'static str {
    match kind {
        SpellKind::Blast => "Blast",
        SpellKind::Convert => "Convert",
        SpellKind::Swarm => "Swarm",
        SpellKind::Invisibility => "Invis",
        SpellKind::Hypnotism => "Hypno",
        SpellKind::Whirlwind => "Whirl",
        SpellKind::LandBridge => "Bridge",
        SpellKind::Lightning => "Bolt",
        SpellKind::Flatten => "Flatten",
        SpellKind::Erosion => "Erode",
        SpellKind::Swamp => "Swamp",
        SpellKind::Earthquake => "Quake",
        SpellKind::Firestorm => "Fire",
        SpellKind::AngelOfDeath => "Angel",
        SpellKind::Volcano => "Volcano",
        SpellKind::Armageddon => "Armageddon",
        SpellKind::GhostArmy => "Ghosts",
        SpellKind::MagicalShield => "Shield",
        SpellKind::Teleport => "Teleport",
        SpellKind::Bloodlust => "Blood",
    }
}

/// The spell to cast when `kind` is aimed at `at` from `origin` (world units: the shaman, or the view on a
/// god level, `cast_origin`); None for spells not cast on a spot (yet): those go with C.
pub fn ground_spell(kind: SpellKind, at: (u16, u16), origin: (u16, u16)) -> Option<Spell> {
    Spell::aimed(kind, at, origin)
}

/// Where a god's spells start (`GameMap::shaman_omni`): the bottom middle of `map`, the view without the panel
/// (window pixels).
pub fn view_bottom_middle(map: Rect) -> Vec2 {
    Vec2::new(map.center().x, map.max.y - 1.0)
}

/// Our bar's spells, in its two rows, about from the first learnt to the mightiest.
pub const OUR_ROWS: [&[SpellKind]; 2] = {
    use SpellKind::*;
    [
        &[
            Blast,
            Convert,
            Swarm,
            Invisibility,
            MagicalShield,
            LandBridge,
            Lightning,
            Hypnotism,
            Whirlwind,
            GhostArmy,
        ],
        &[
            Swamp,
            Flatten,
            Erosion,
            Earthquake,
            Firestorm,
            AngelOfDeath,
            Volcano,
            Bloodlust,
            Armageddon,
            Teleport,
        ],
    ]
};

/// The original panel's spells, row by row, each row centred.
pub const ROWS: [&[SpellKind]; 6] = {
    use SpellKind::*;
    [
        &[AngelOfDeath, Volcano],
        &[Earthquake, Erosion, Firestorm],
        &[Whirlwind, Swamp, Flatten],
        &[LandBridge, Lightning, Hypnotism],
        &[Swarm, Invisibility, MagicalShield],
        &[GhostArmy, Blast, Convert],
    ]
};

/// A hidden spell that takes another's place on the panel when the level gives it: Bloodlust, Ghost Army's.
pub const STAND_INS: [(SpellKind, SpellKind); 1] = [(SpellKind::Bloodlust, SpellKind::GhostArmy)];

/// The panel's icon of a spell (`hfx0-0.dat` 1057-1074, drawn in the panel's dark ink): Armageddon's scales at 1057,
/// models 2-17 in order from 1058 (Blast; Angel of Death, 13, is 1069), Teleport at 1074. None for the spells without
/// one (Magical Shield, Bloodlust): their name stands in.
pub fn panel_glyph(kind: SpellKind) -> Option<usize> {
    match kind {
        SpellKind::Armageddon => Some(1057),
        SpellKind::Teleport => Some(1074),
        SpellKind::MagicalShield | SpellKind::Bloodlust => None,
        k => Some(1056 + k.model() as usize),
    }
}

/// The glyph a spell's discovery flies to its tile (`hfx0-0.dat`, rev/worship.md "Discovery cinematic: the reward
/// flies to the panel" [exe]): models 1-17 at 1057-1073, Armageddon (18) the small "?" 1056, Magical Shield 414,
/// Bloodlust 415, Teleport 1074; drawn in its own colours, untinted.
pub fn reward_glyph(kind: SpellKind) -> usize {
    match kind {
        SpellKind::Armageddon => 1056,
        SpellKind::MagicalShield => 414,
        SpellKind::Bloodlust => 415,
        SpellKind::Teleport => 1074,
        k => 1056 + k.model() as usize,
    }
}

/// The panel's icon of a spell without the original files, under `assets/`.
pub fn generated_glyph_asset(kind: SpellKind) -> String {
    let name = match kind {
        SpellKind::Blast => "blast",
        SpellKind::Convert => "convert",
        SpellKind::Swarm => "swarm",
        SpellKind::Invisibility => "invisibility",
        SpellKind::Hypnotism => "hypnotism",
        SpellKind::Whirlwind => "whirlwind",
        SpellKind::LandBridge => "land-bridge",
        SpellKind::Lightning => "lightning",
        SpellKind::Flatten => "flatten",
        SpellKind::Erosion => "erosion",
        SpellKind::Swamp => "swamp",
        SpellKind::Earthquake => "earthquake",
        SpellKind::Firestorm => "firestorm",
        SpellKind::AngelOfDeath => "angel-of-death",
        SpellKind::Volcano => "volcano",
        SpellKind::Armageddon => "armageddon",
        SpellKind::GhostArmy => "ghost-army",
        SpellKind::MagicalShield => "magical-shield",
        SpellKind::Teleport => "teleport",
        SpellKind::Bloodlust => "bloodlust",
    };
    format!("icons/spells/{name}.png")
}

/// Our tiles' width at most, and their icon's height, pixels.
const TILE_WIDTH: f32 = 82.0;
const ICON: f32 = 30.0;

/// The slot (index in `slots`) of `kind`.
fn slot_of(slots: &[SpellSlot], kind: SpellKind) -> Option<usize> {
    slots.iter().position(|s| s.kind == kind)
}

/// The player's spells on `map` (`GameMap::spell_books`).
pub fn player_book(map: &GameMap) -> &SpellBook {
    &map.tribe_state[PLAYER as usize].spells
}

#[derive(Component)]
pub(crate) struct Tile(pub usize);
#[derive(Component)]
struct TileLabel(usize);
#[derive(Component)]
struct TileIcon(usize);
#[derive(Component)]
struct TileBadge(usize);
/// One of a tile's marks, in the badge's place, shown while it is the tile's.
#[derive(Component)]
struct MarkView(usize, Mark);
#[derive(Component)]
struct DotView(usize, u8);
/// The bar of slot `i`'s tile (`progress_bar`).
#[derive(Component)]
pub(super) struct ChargeBar(pub usize);
#[derive(Component)]
struct SpellInfo;

/// The panel's icons without the original files (`generated_glyph_asset`), loaded once: whichever of this
/// and `IconImages`'s original sprites applies to `LevelList.original_art` is the one with anything in it.
#[derive(Resource, Default)]
struct GeneratedSpellIcons(HashMap<SpellKind, Handle<Image>>);

fn load_generated_icons(
    levels: Res<LevelList>,
    assets: Res<AssetServer>,
    mut icons: ResMut<GeneratedSpellIcons>,
) {
    if levels.original_art {
        return;
    }
    icons.0 = SpellKind::ALL
        .iter()
        .map(|&k| (k, assets.load(generated_glyph_asset(k))))
        .collect();
}

/// A spell's glyph to fly to the panel (`discovery`): the original's in dark ink, else the generated one.
#[derive(bevy::ecs::system::SystemParam)]
pub struct FlyingGlyphs<'w> {
    icons: ResMut<'w, crate::tooltip::IconImages>,
    images: ResMut<'w, Assets<Image>>,
    generated: Res<'w, GeneratedSpellIcons>,
}

impl FlyingGlyphs<'_> {
    /// `hfx0-0.dat` sprite `index` from the install, and its size in pixels.
    pub fn sprite(&mut self, index: usize) -> Option<(Handle<Image>, Vec2)> {
        self.icons.sprite(index, &mut self.images)
    }

    /// Whether the install's sprites are there to draw with.
    pub fn original(&self) -> bool {
        self.icons.original()
    }

    pub fn glyph(&mut self, kind: SpellKind) -> Option<(Handle<Image>, Color)> {
        let original = self
            .icons
            .sprite(reward_glyph(kind), &mut self.images)
            .map(|g| (g.0, Color::WHITE));
        original.or_else(|| {
            self.generated
                .0
                .get(&kind)
                .map(|h| (h.clone(), ICON_OVER_WORLD))
        })
    }
}

/// Where each spell's tile is on screen (`discovery`).
#[derive(bevy::ecs::system::SystemParam)]
pub struct SpellTiles<'w, 's> {
    map: Res<'w, CurrentMap>,
    tiles: Query<
        'w,
        's,
        (
            &'static Tile,
            &'static UiGlobalTransform,
            &'static ComputedNode,
        ),
    >,
}

impl SpellTiles<'_, '_> {
    /// The centre of `kind`'s tile, logical pixels, once laid out.
    pub fn centre(&self, kind: SpellKind) -> Option<Vec2> {
        let slot = slot_of(&player_book(&self.map.0).slots, kind)?;
        let (_, at, node) = self
            .tiles
            .iter()
            .find(|(t, _, n)| t.0 == slot && n.size() != Vec2::ZERO)?;
        Some(at.translation * node.inverse_scale_factor())
    }
}

pub struct SpellsPlugin;

impl Plugin for SpellsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SelectedSpell>()
            .init_resource::<GeneratedSpellIcons>()
            .add_systems(Startup, (spawn_tab, load_generated_icons))
            .add_systems(
                Update,
                (
                    (
                        tile_clicks.after(crate::units::SimStep),
                        pause_clicks,
                        cast_selected,
                        aim_and_cast
                            .after(crate::units::UnitInput)
                            .after(crate::hover::HoverSystems),
                    )
                        .chain()
                        .in_set(crate::menu::Gameplay)
                        .run_if(not(crate::input_lock::input_locked)),
                    (
                        update_tiles.before(crate::progress_bar::DrawBars),
                        show_given_rows,
                    ),
                    update_info,
                )
                    .chain(),
            );
    }
}

fn spawn_tab(
    mut commands: Commands,
    tabs: Query<(Entity, &TabContent)>,
    look: Res<super::PanelLook>,
    assets: Res<AssetServer>,
) {
    if let Some((entity, _)) = tabs.iter().find(|(_, t)| t.0 == 0) {
        commands.entity(entity).with_children(|c| match *look {
            super::PanelLook::Ours => {
                let marks = Mark::ALL.map(|m| assets.load(m.asset()));
                spawn_spells(c, &SpellBook::new().slots, &marks)
            }
            super::PanelLook::Original => super::original_spells::spawn(c, &SpellBook::new().slots),
        });
    }
}

/// A row or tile of the panel shown only while the player's book has one of these spells (Teleport's on
/// the original panel, Bloodlust's).
#[derive(Component)]
pub(super) struct GivenOnly(pub Vec<usize>);

/// A tile hidden while the book has this spell, which takes its place (Ghost Army's, for Bloodlust: `STAND_INS`).
#[derive(Component)]
pub(super) struct UnlessGiven(pub usize);

fn spawn_spells(c: &mut ChildSpawnerCommands, slots: &[SpellSlot], marks: &[Handle<Image>; 2]) {
    c.spawn(Node {
        flex_direction: FlexDirection::Column,
        width: percent(100),
        row_gap: px(4),
        ..default()
    })
    .with_children(|rows| {
        for kinds in OUR_ROWS {
            rows.spawn(Node {
                flex_grow: 1.0,
                flex_basis: px(0),
                column_gap: px(4),
                ..default()
            })
            .with_children(|r| {
                for &kind in kinds {
                    let Some(i) = slot_of(slots, kind) else {
                        continue;
                    };
                    spawn_tile(r, i, marks);
                }
            });
        }
    });
    c.spawn((SpellInfo, style::info_box()));
}

/// The tile of slot `i`: its charge dots and badge on top, its icon, its name, and its charge bar at the bottom
/// (`progress_bar`, as a training unit's).
fn spawn_tile<'a>(
    parent: &'a mut ChildSpawnerCommands,
    i: usize,
    marks: &[Handle<Image>; 2],
) -> EntityCommands<'a> {
    let mut tile = parent.spawn((
        Tile(i),
        crate::ui_button::button(),
        Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            min_width: px(0),
            max_width: px(TILE_WIDTH),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            padding: UiRect::axes(px(3), px(2)),
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::all(px(4)),
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundGradient::default(),
        BorderColor::all(Color::NONE),
        BoxShadow::default(),
    ));
    tile.with_children(|tile| {
        tile.spawn(Node {
            width: percent(100),
            height: px(DOT),
            column_gap: px(2),
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|row| {
            for n in 0..MAX_CHARGES {
                row.spawn((
                    DotView(i, n),
                    Node {
                        width: px(DOT),
                        height: px(DOT),
                        flex_shrink: 0.0,
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor(Color::NONE),
                    BorderColor::all(Color::NONE),
                ));
            }
            row.spawn((
                TileBadge(i),
                style::text("", 9.0, GOLD),
                TextLayout::default().with_no_wrap(),
                Node {
                    margin: UiRect::left(auto()),
                    ..default()
                },
            ));
            for (mark, image) in Mark::ALL.into_iter().zip(marks) {
                row.spawn((
                    MarkView(i, mark),
                    ImageNode::new(image.clone()).with_color(CREAM),
                    Node {
                        display: Display::None,
                        width: px(MARK),
                        height: px(MARK),
                        flex_shrink: 0.0,
                        ..default()
                    },
                ));
            }
        });
        tile.spawn((
            TileIcon(i),
            ImageNode::default().with_color(CREAM),
            Node {
                display: Display::None,
                height: px(ICON),
                ..default()
            },
        ));
        tile.spawn((
            TileLabel(i),
            style::text("", NAME, CREAM),
            TextLayout::default().with_no_wrap(),
        ));
        let bar = crate::progress_bar::ProgressBar::horizontal(crate::progress_bar::FILL, true);
        crate::progress_bar::spawn(
            tile,
            bar,
            Node {
                width: percent(100),
                height: px(3),
                ..default()
            },
        )
        .insert(ChargeBar(i));
    });
    tile
}

/// Rows and tiles shown only while the book has one of their spells (`GivenOnly`), tiles hidden while it has the one
/// taking their place (`UnlessGiven`).
fn show_given_rows(
    map: Res<CurrentMap>,
    mut parts: Query<
        (Option<&GivenOnly>, Option<&UnlessGiven>, &mut Node),
        Or<(With<GivenOnly>, With<UnlessGiven>)>,
    >,
) {
    let book = player_book(&map.0);
    let given = |i: usize| {
        book.slots
            .get(i)
            .is_some_and(|s| s.availability != Availability::Hidden)
    };
    for (only, unless, mut node) in &mut parts {
        let shown = only.is_none_or(|o| o.0.iter().any(|&i| given(i)))
            && unless.is_none_or(|u| !given(u.0));
        let display = if shown { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
    }
}

/// The size of a tile's name, and of the "?" of a spell to discover.
const NAME: f32 = 10.0;
const UNKNOWN: f32 = 22.0;

/// A charge dot's size, pixels, and its colours: loaded, gifted, and a hollow's (a dark pit).
const DOT: f32 = 8.0;
const LOADED: Color = Color::srgb(0.45, 0.76, 1.0);
const GIFTED: Color = Color::srgb(1.0, 0.76, 0.25);
const HOLLOW: Color = Color::srgba(0.0, 0.0, 0.0, 0.45);

/// A mark's size, pixels.
const MARK: f32 = 11.0;

/// The fill of a learnt spell's tile, and of a gift's.
const LEARNT_FILL: Color = Color::srgb(0.20, 0.36, 0.56);
const GIFT_FILL: Color = Color::srgb(0.66, 0.42, 0.10);

/// The selected tile's border, and the glow round it.
const SELECTED: Color = Color::srgb(0.97, 0.99, 1.0);

/// How far a dimmed tile's fill goes to the dark, and how opaque its icon and name stay.
const DIMMED_FILL: f32 = 0.62;
const DIMMED_INK: f32 = 0.40;

/// A dot's fill and rim.
fn dot_colors(dot: Dot) -> (Color, Color) {
    match dot {
        Dot::Loaded => (LOADED, EDGE),
        Dot::Gift => (GIFTED, EDGE),
        Dot::Empty => (HOLLOW, Color::WHITE.with_alpha(0.25)),
    }
}

/// A tile's fill, and its edge while neither hovered nor selected.
fn tile_colors(style: TileStyle, dimmed: bool, hovered: bool) -> (BackgroundGradient, Color) {
    let filled = |c: Color, edge: Color| {
        let c = if dimmed { c.mix(&EDGE, DIMMED_FILL) } else { c };
        let c = if hovered { c.lighter(0.08) } else { c };
        let edge = if dimmed {
            edge.mix(&EDGE, DIMMED_FILL)
        } else {
            edge
        };
        (shade(c, c.mix(&EDGE, 0.45)), edge)
    };
    match style {
        TileStyle::Empty => {
            let hollow = Color::BLACK.with_alpha(0.18);
            (shade(hollow, hollow), Color::NONE)
        }
        TileStyle::Unknown => (shade(SLATE_DARK, EDGE), EDGE),
        TileStyle::Gift => filled(GIFT_FILL, GIFTED.mix(&GIFT_FILL, 0.4)),
        TileStyle::Learnt => filled(LEARNT_FILL, EDGE_LIGHT),
    }
}

/// The glow round the selected tile (`Outline` is `script_flash`'s).
fn selected_glow(selected: bool) -> BoxShadow {
    if selected {
        BoxShadow::new(SELECTED, px(0), px(0), px(1), px(4))
    } else {
        BoxShadow::default()
    }
}

/// The colour of a tile's icon and name.
fn ink(dimmed: bool) -> Color {
    CREAM.with_alpha(if dimmed { DIMMED_INK } else { 1.0 })
}

fn tile_clicks(
    q: Query<(&Interaction, &Tile), Changed<Interaction>>,
    map: Res<CurrentMap>,
    mut selected: ResMut<SelectedSpell>,
    mut blueprint: ResMut<crate::blueprint::Blueprint>,
    mut sounds: MessageWriter<PlaySound>,
) {
    let book = player_book(&map.0);
    for (interaction, tile) in &q {
        let slot = &book.slots[tile.0];
        if *interaction == Interaction::Pressed && selectable(slot) {
            selected.0 = Some(slot.kind);
            blueprint.put_away();
            sounds.write(PlaySound::flat(SoundCue::SpellButton));
        }
    }
}

/// Whether a left click on `slot`'s tile picks the spell up: not an empty slot nor a "?" still to discover.
pub fn selectable(slot: &SpellSlot) -> bool {
    !matches!(
        slot.availability,
        Availability::Hidden | Availability::Discoverable
    )
}

/// The command a right click on `slot`'s tile sends: pause or resume its recharge, only for a spell discovered and
/// recharging with mana (known).
pub fn pause_toggle(slot: &SpellSlot) -> Option<Command> {
    (slot.availability == Availability::Known).then_some(Command::PauseSpell {
        player: PLAYER,
        kind: slot.kind,
        paused: !slot.paused,
    })
}

/// Right click on a spell's tile toggles its pause (`pause_toggle`).
fn pause_clicks(
    mouse: Res<ButtonInput<MouseButton>>,
    tiles: Query<(&Interaction, &Tile)>,
    map: Res<CurrentMap>,
    mut schedule: ResMut<crate::units::GameSchedule>,
) {
    let book = player_book(&map.0);
    if !mouse.just_pressed(MouseButton::Right) {
        return;
    }
    if let Some(command) = tiles
        .iter()
        .find(|(i, _)| **i == Interaction::Hovered)
        .and_then(|(_, tile)| pause_toggle(&book.slots[tile.0]))
    {
        schedule.issue(command);
    }
}

/// Spells not cast on a spot: C makes the shaman jump (the spell effects come later).
fn cast_selected(
    keys: crate::keymap::Shortcuts,
    selected: Res<SelectedSpell>,
    mut schedule: ResMut<crate::units::GameSchedule>,
) {
    if let (true, Some(kind)) = (
        keys.just_pressed(crate::keymap::Shortcut::CastSelf),
        selected.0,
    ) && ground_spell(kind, (0, 0), (0, 0)).is_none()
    {
        schedule.issue(Command::CastSelf {
            player: PLAYER,
            kind,
        });
    }
}

/// Spell aimed on the map: cursor look under the mouse, left click casts it there when it
/// applies, then puts the spell away; right click puts it away. The selection of units is kept.
#[allow(clippy::too_many_arguments)]
fn aim_and_cast(
    mouse: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window>,
    ui: Query<&Interaction>,
    cams: Query<(&Camera, &GlobalTransform), With<GameCamera>>,
    (params, panel): (Res<CurveParamsRes>, Res<crate::hud::PanelArea>),
    rig: Res<CameraRig>,
    map: Res<CurrentMap>,
    mut schedule: ResMut<crate::units::GameSchedule>,
    mut selected: ResMut<SelectedSpell>,
    mut look: ResMut<CursorLook>,
    (hovered, mut sounds): (Res<crate::hover::Hovered>, MessageWriter<PlaySound>),
) {
    let cursor = windows.iter().next().and_then(Window::cursor_position);
    let over_ui = ui.iter().any(|i| *i != Interaction::None);
    let on_map = cursor.filter(|c| panel.on_map(*c) && !over_ui);
    let (Some(kind), Some(c)) = (selected.0, on_map) else {
        // Only its own look: a blueprint sets the cursor too.
        if matches!(*look, CursorLook::Spell { .. }) {
            look.set_if_neq(CursorLook::Arrow);
        }
        return;
    };
    if mouse.just_pressed(MouseButton::Right) {
        selected.0 = None;
        look.set_if_neq(CursorLook::Arrow);
        return;
    }
    let pick = |at: Vec2| {
        cams.iter().next().and_then(|cam| {
            let ray = cam.0.viewport_to_world(cam.1, at).ok()?;
            pick_ground(
                &map.0.terrain,
                rig.focus,
                &params.0,
                ray.origin,
                *ray.direction,
            )
        })
    };
    let origin = if map.0.shaman_omni {
        world_units(pick(view_bottom_middle(panel.map())).unwrap_or(rig.focus))
    } else {
        map.0.shaman_of(PLAYER).map_or((0, 0), |u| (u.x, u.z))
    };
    let target = crate::units::selection::hovered_aim_point(&map.0, hovered.0)
        .or_else(|| pick(c).map(world_units));
    let spell = target.and_then(|at| ground_spell(kind, at, origin));
    let ready = player_book(&map.0).slot(kind).is_some_and(|s| s.can_cast());
    let valid = spell.filter(|s| ready && map.0.can_cast(PLAYER, s));
    look.set_if_neq(CursorLook::Spell {
        kind,
        valid: valid.is_some(),
    });
    if let (true, Some(spell)) = (mouse.just_pressed(MouseButton::Left), valid) {
        let on = match hovered.0 {
            Some(crate::hover::HoverTarget::Unit(id)) => Some(id),
            _ => None,
        };
        schedule.issue(Command::Cast {
            player: PLAYER,
            spell,
            on,
        });
        sounds.write(PlaySound::flat(SoundCue::Click));
        selected.0 = None;
        look.set_if_neq(CursorLook::Arrow);
    }
}

fn update_tiles(
    map: Res<CurrentMap>,
    selected: Res<SelectedSpell>,
    mut tiles: Query<
        (
            &Tile,
            &Interaction,
            &mut BackgroundGradient,
            &mut BorderColor,
            &mut BoxShadow,
        ),
        (Without<DotView>, Without<super::original_panel::Framed>),
    >,
    mut labels: Query<
        (&TileLabel, &mut Text, &mut TextFont, &mut TextColor),
        (Without<TileBadge>, Without<TileIcon>, Without<DotView>),
    >,
    mut badges: Query<(&TileBadge, &mut Text), Without<TileLabel>>,
    mut glyphs: Query<
        (&TileIcon, &mut ImageNode, &mut Node),
        (Without<TileLabel>, Without<DotView>),
    >,
    mut marks: Query<(&MarkView, &mut Node), (Without<TileIcon>, Without<DotView>)>,
    generated: Res<GeneratedSpellIcons>,
    mut dot_views: Query<
        (&DotView, &mut BackgroundColor, &mut BorderColor, &mut Node),
        Without<Tile>,
    >,
    mut bars: Query<(
        &ChargeBar,
        &mut crate::progress_bar::ProgressBar,
        &mut Visibility,
    )>,
) {
    let book = player_book(&map.0);
    let views: Vec<TileView> = book.slots.iter().map(tile_view).collect();
    for (tile, interaction, mut bg, mut border, mut glow) in &mut tiles {
        let v = &views[tile.0];
        let hovered = *interaction != Interaction::None;
        let (fill, edge) = tile_colors(v.style, v.dimmed(), hovered);
        bg.set_if_neq(fill);
        let is_selected =
            selected.0 == Some(book.slots[tile.0].kind) && v.style != TileStyle::Empty;
        border.set_if_neq(BorderColor::all(
            match (is_selected, interaction, v.style) {
                (true, _, _) => SELECTED,
                (_, _, TileStyle::Empty) => Color::NONE,
                (_, Interaction::Hovered, _) => CREAM,
                _ => edge,
            },
        ));
        glow.set_if_neq(selected_glow(is_selected));
    }
    for (icon, mut image, mut node) in &mut glyphs {
        let shown = match views[icon.0].style {
            TileStyle::Learnt | TileStyle::Gift => generated.0.get(&book.slots[icon.0].kind),
            TileStyle::Unknown | TileStyle::Empty => None,
        };
        let display = if shown.is_some() {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
        if let Some(h) = shown.filter(|h| image.image != **h) {
            image.image = h.clone();
        }
        let tint = ink(views[icon.0].dimmed());
        if image.color != tint {
            image.color = tint;
        }
    }
    for (mark, mut node) in &mut marks {
        let display = if views[mark.0].mark == Some(mark.1) {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
    }
    for (l, mut text, mut font, mut color) in &mut labels {
        let v = &views[l.0];
        color.set_if_neq(TextColor(ink(v.dimmed())));
        if text.0 != v.label {
            text.0 = v.label.to_string();
            font.font_size = FontSize::Px(if v.style == TileStyle::Unknown {
                UNKNOWN
            } else {
                NAME
            });
        }
    }
    for (b, mut text) in &mut badges {
        let badge = views[b.0].badge.unwrap_or_default();
        if text.0 != badge {
            text.0 = badge.into();
        }
    }
    for (dot, mut bg, mut rim, mut node) in &mut dot_views {
        let shown = views[dot.0].dots.get(dot.1 as usize).copied();
        let display = if shown.is_some() {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
        if let Some(d) = shown {
            let (fill, edge) = dot_colors(d);
            bg.set_if_neq(BackgroundColor(fill));
            rim.set_if_neq(BorderColor::all(edge));
        }
    }
    for (bar, mut widget, mut vis) in &mut bars {
        // Hidden, not removed, while no charge is on its way: the tile keeps its layout.
        let progress = views[bar.0].progress;
        vis.set_if_neq(if progress.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        let (mana, cost) = progress.unwrap_or((0, 1));
        let shown = crate::progress_bar::ProgressBar {
            fill: mana as f32 / cost.max(1) as f32,
            fine: Some((mana, cost)),
            blocked: book.slots[bar.0].paused,
            ..*widget
        };
        if *widget != shown {
            *widget = shown;
        }
    }
}

fn update_info(
    map: Res<CurrentMap>,
    selected: Res<SelectedSpell>,
    tiles: Query<(&Tile, &Interaction)>,
    mut info: Query<&mut Text, With<SpellInfo>>,
) {
    let book = player_book(&map.0);
    let hovered = tiles
        .iter()
        .find(|(_, i)| **i == Interaction::Hovered)
        .map(|(t, _)| &book.slots[t.0]);
    let selected = selected.0.and_then(|k| book.slot(k));
    let text = hovered.or(selected).map(describe).unwrap_or_default();
    for mut t in &mut info {
        if t.0 != text {
            t.0.clone_from(&text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot(kind: SpellKind, a: Availability) -> SpellSlot {
        SpellSlot::new(kind, a)
    }

    #[test]
    fn views_per_state() {
        assert_eq!(
            tile_view(&slot(SpellKind::Blast, Availability::Hidden)).style,
            TileStyle::Empty
        );
        let unknown = tile_view(&slot(SpellKind::Blast, Availability::Discoverable));
        assert_eq!((unknown.style, unknown.label), (TileStyle::Unknown, "?"));
        let gift = tile_view(&slot(SpellKind::Blast, Availability::Provided { shots: 2 }));
        assert_eq!(
            (gift.style, gift.progress),
            (TileStyle::Gift, None),
            "no recharge"
        );
        assert_eq!(
            gift.dots,
            [Dot::Gift, Dot::Gift, Dot::Empty, Dot::Empty],
            "gifted uses in the blast's room of 4"
        );
        let volcano = tile_view(&slot(
            SpellKind::Volcano,
            Availability::Provided { shots: 1 },
        ));
        assert_eq!(volcano.dots, [Dot::Gift], "a volcano holds one");
    }

    #[test]
    fn unlimited_is_ready_and_free() {
        let v = tile_view(&slot(SpellKind::Teleport, Availability::Unlimited));
        assert_eq!(
            (v.style, v.label, v.badge.as_deref(), v.progress),
            (TileStyle::Learnt, "Teleport", Some("free"), None)
        );
        assert!(v.dots.iter().all(|&d| d == Dot::Loaded));
        assert!(
            describe(&slot(SpellKind::Teleport, Availability::Unlimited)).contains("Unlimited")
        );
    }

    #[test]
    fn known_shows_its_charges_and_the_one_on_its_way() {
        let mut s = slot(SpellKind::Blast, Availability::Known);
        let empty = tile_view(&s);
        assert_eq!(empty.dots, [Dot::Empty; 4], "4 hollows: no charge");
        assert!(empty.dimmed());
        s.charges = 2;
        s.recharge = 20;
        let v = tile_view(&s);
        assert_eq!((v.style, v.progress), (TileStyle::Learnt, Some((20, 40))));
        assert_eq!(v.dots, [Dot::Loaded, Dot::Loaded, Dot::Empty, Dot::Empty]);
        s.charges = 4;
        s.recharge = 0;
        assert_eq!(tile_view(&s).progress, None, "full spells hide the bar");
    }

    #[test]
    fn a_known_spell_is_ready_with_a_charge_paused_or_not() {
        let mut s = slot(SpellKind::Blast, Availability::Known);
        assert!(!tile_view(&s).ready);
        s.charges = 1;
        assert!(tile_view(&s).ready);
        s.paused = true;
        assert!(tile_view(&s).ready, "still cast while paused");
        for a in [Availability::Provided { shots: 1 }, Availability::Unlimited] {
            assert!(tile_view(&slot(SpellKind::Blast, a)).ready, "{a:?}");
        }
    }

    #[test]
    fn only_a_known_spell_without_a_charge_is_dimmed() {
        for a in [
            Availability::Hidden,
            Availability::Discoverable,
            Availability::Provided { shots: 1 },
            Availability::Unlimited,
        ] {
            assert!(!tile_view(&slot(SpellKind::Blast, a)).dimmed(), "{a:?}");
        }
    }

    #[test]
    fn learnt_gift_and_dimmed_tiles_differ_in_lightness_or_mark() {
        let grey = |style, dimmed| {
            let (fill, _) = tile_colors(style, dimmed, false);
            let Gradient::Linear(g) = &fill.0[0] else {
                panic!("a linear gradient")
            };
            g.stops[0].color.luminance()
        };
        let learnt = grey(TileStyle::Learnt, false);
        assert!(learnt > 2.0 * grey(TileStyle::Learnt, true));
        assert_ne!(learnt, grey(TileStyle::Gift, false));
        assert_ne!(ink(true), ink(false));
    }

    #[test]
    fn the_marks_are_there() {
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        for m in Mark::ALL {
            assert!(assets.join(m.asset()).is_file(), "{m:?}");
        }
    }

    #[test]
    fn a_known_spells_gifted_charges_come_first() {
        let mut s = slot(SpellKind::Blast, Availability::Known);
        (s.charges, s.gifted) = (3, 1);
        assert_eq!(
            tile_view(&s).dots,
            [Dot::Gift, Dot::Loaded, Dot::Loaded, Dot::Empty]
        );
        (s.charges, s.gifted) = (1, 3);
        assert_eq!(
            tile_view(&s).dots,
            [Dot::Gift, Dot::Empty, Dot::Empty, Dot::Empty],
            "never more than its charges"
        );
    }

    #[test]
    fn right_click_toggles_the_pause_of_known_spells_only() {
        let mut s = slot(SpellKind::Blast, Availability::Known);
        assert_eq!(
            pause_toggle(&s),
            Some(Command::PauseSpell {
                player: PLAYER,
                kind: SpellKind::Blast,
                paused: true
            })
        );
        s.paused = true;
        assert_eq!(
            pause_toggle(&s),
            Some(Command::PauseSpell {
                player: PLAYER,
                kind: SpellKind::Blast,
                paused: false
            })
        );
        for a in [
            Availability::Hidden,
            Availability::Discoverable,
            Availability::Provided { shots: 2 },
            Availability::Unlimited,
        ] {
            assert_eq!(pause_toggle(&slot(SpellKind::Blast, a)), None, "{a:?}");
        }
    }

    #[test]
    fn only_spells_in_hand_are_picked_up() {
        assert!(!selectable(&slot(SpellKind::Blast, Availability::Hidden)));
        assert!(!selectable(&slot(
            SpellKind::Blast,
            Availability::Discoverable
        )));
        for a in [
            Availability::Provided { shots: 1 },
            Availability::Unlimited,
            Availability::Known,
        ] {
            assert!(selectable(&slot(SpellKind::Blast, a)));
        }
    }

    #[test]
    fn paused_tiles_say_so() {
        let mut s = slot(SpellKind::Blast, Availability::Known);
        s.charges = 1;
        s.paused = true;
        let v = tile_view(&s);
        assert_eq!(
            (v.mark, v.progress),
            (Some(Mark::Paused), Some((0, 40))),
            "the bar stays, frozen"
        );
        assert!(describe(&s).contains("paused"));
        s.paused = false;
        assert!(describe(&s).contains("right click to pause"));
    }

    #[test]
    fn describe_mentions_state() {
        assert!(
            describe(&slot(SpellKind::Flatten, Availability::Discoverable)).contains("Discover")
        );
        assert!(
            describe(&slot(
                SpellKind::Volcano,
                Availability::Provided { shots: 1 }
            ))
            .contains("1 use left")
        );
    }

    #[test]
    fn only_spot_spells_are_aimed() {
        assert_eq!(
            ground_spell(SpellKind::Teleport, (5, 6), (0, 0)),
            Some(Spell::Teleport { to: (5, 6) })
        );
        assert_eq!(
            ground_spell(SpellKind::Blast, (5, 6), (0, 0)),
            Some(Spell::Blast { at: (5, 6) })
        );
        assert_eq!(
            ground_spell(SpellKind::LandBridge, (5 * 512 + 9, 6 * 512), (512, 1023)),
            Some(Spell::LandBridge {
                from: (1, 1),
                to: (5, 6)
            })
        );
        assert_eq!(
            ground_spell(SpellKind::Lightning, (700, 900), (0, 0)),
            Some(Spell::Lightning { at: (700, 900) })
        );
        assert_eq!(
            ground_spell(SpellKind::Flatten, (5 * 512 + 300, 6 * 512 + 9), (0, 0)),
            Some(Spell::Flatten {
                at: (5 * 512 + 300, 6 * 512 + 9)
            }),
            "the exact point"
        );
        assert_eq!(
            ground_spell(SpellKind::Erosion, (5 * 512 + 9, 6 * 512), (0, 0)),
            Some(Spell::Erode { at: (5, 6) })
        );
        assert_eq!(
            ground_spell(SpellKind::MagicalShield, (5, 6), (0, 0)),
            Some(Spell::MagicalShield { at: (5, 6) })
        );
        assert_eq!(
            ground_spell(SpellKind::Bloodlust, (5, 6), (0, 0)),
            Some(Spell::Bloodlust { at: (5, 6) })
        );
        assert_eq!(
            ground_spell(SpellKind::Invisibility, (5, 6), (0, 0)),
            Some(Spell::Invisibility { at: (5, 6) })
        );
        assert_eq!(
            ground_spell(SpellKind::Swarm, (5, 6), (0, 0)),
            Some(Spell::Swarm { at: (5, 6) })
        );
        assert_eq!(
            ground_spell(SpellKind::AngelOfDeath, (5, 6), (0, 0)),
            Some(Spell::AngelOfDeath { at: (5, 6) })
        );
    }

    #[test]
    fn a_gods_spells_start_at_the_bottom_middle_of_the_view() {
        let at = view_bottom_middle(Rect::new(200.0, 0.0, 1000.0, 600.0));
        assert_eq!(at, Vec2::new(600.0, 599.0));
    }

    #[test]
    fn the_panels_glyphs_follow_the_spell_models() {
        assert_eq!(panel_glyph(SpellKind::Blast), Some(1058));
        assert_eq!(panel_glyph(SpellKind::AngelOfDeath), Some(1069));
        assert_eq!(panel_glyph(SpellKind::Convert), Some(1073));
        assert_eq!(panel_glyph(SpellKind::Armageddon), Some(1057));
        assert_eq!(panel_glyph(SpellKind::Teleport), Some(1074));
        assert_eq!(panel_glyph(SpellKind::MagicalShield), None);
        let glyphs: std::collections::BTreeSet<usize> = SpellKind::ALL
            .iter()
            .filter_map(|&k| panel_glyph(k))
            .collect();
        assert_eq!(glyphs, (1057..=1074).collect(), "1057-1074, each once");
    }

    #[test]
    fn a_discovery_flies_the_reward_glyph_shield_and_bloodlust_their_own() {
        assert_eq!(reward_glyph(SpellKind::Blast), 1058);
        assert_eq!(reward_glyph(SpellKind::Convert), 1073);
        assert_eq!(reward_glyph(SpellKind::Armageddon), 1056);
        assert_eq!(reward_glyph(SpellKind::MagicalShield), 414);
        assert_eq!(reward_glyph(SpellKind::Bloodlust), 415);
        assert_eq!(reward_glyph(SpellKind::Teleport), 1074);
    }

    #[test]
    fn every_spell_has_its_own_generated_icon() {
        let files: std::collections::BTreeSet<String> = SpellKind::ALL
            .iter()
            .map(|&k| generated_glyph_asset(k))
            .collect();
        assert_eq!(files.len(), SpellKind::ALL.len(), "no two spells share one");
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        for file in files {
            assert!(assets.join(&file).is_file(), "{file}");
        }
    }

    #[test]
    fn every_spell_has_one_place_on_the_panel() {
        let once = |rows: &[&[SpellKind]], others: &[SpellKind]| {
            for kind in SpellKind::ALL {
                let places = rows.iter().flat_map(|r| r.iter()).chain(others);
                assert_eq!(places.filter(|&&k| k == kind).count(), 1, "{kind:?}");
            }
        };
        let bloodlust = STAND_INS[0].0;
        once(&OUR_ROWS, &[]);
        assert_eq!(OUR_ROWS.map(|r| r.len()), [10, 10], "the same columns");
        once(
            &ROWS,
            &[bloodlust, SpellKind::Teleport, SpellKind::Armageddon],
        );
        assert_eq!(ROWS.map(|r| r.len()), [2, 3, 3, 3, 3, 3]);
        assert_eq!(
            ROWS[5],
            [SpellKind::GhostArmy, SpellKind::Blast, SpellKind::Convert],
            "the last row"
        );
        let book = SpellBook::new();
        assert!(
            SpellKind::ALL
                .iter()
                .all(|&k| slot_of(&book.slots, k).is_some())
        );
    }

    #[test]
    fn demo_book_covers_every_state() {
        let styles: Vec<TileStyle> = SpellBook::demo()
            .slots
            .iter()
            .map(|s| tile_view(s).style)
            .collect();
        for st in [
            TileStyle::Empty,
            TileStyle::Unknown,
            TileStyle::Gift,
            TileStyle::Learnt,
        ] {
            assert!(styles.contains(&st), "{st:?} missing");
        }
    }
}
