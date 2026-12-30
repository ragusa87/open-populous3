//! The rendered tooltip of a building, a tree, a totem or a vehicle (docs/specs/tooltips.md): its name, a line or two of
//! text, then slot rows of icons, one per place or piece (`GameMap::people_slots`, `wood_slots`): the
//! people in it or at work on it, its wood. Long rows wrap (`line_lengths`). It shows after resting the
//! cursor on the thing or at once on a right click, stands above it and stays while the cursor is on
//! the thing or on it (`sticky`), so a person's slot can be clicked to add that unit to the selection. A person is the
//! original teal figure of its kind when allowed (`hfx0-0.dat`, `IconImages`, shared with the panel), greyed when the slot is empty; a
//! piece of wood the original log, greyed when missing. Else the icons are generated here, a silhouette per
//! unit kind in its tribe's colour, a log.

use crate::buildings::{BuildingView, ModelHeights};
use crate::camera::GameCamera;
use crate::nature::{TreeModel, TreeView, size_factor};
use crate::texts::{t, t_name, t_with};
use crate::ui_button::Interaction;
use crate::units::selection::Selection;
use crate::world::{CurrentMap, LevelList};
use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use game_core::building::{BuildingId, BuildingKind, Reward};
use game_core::errand::Errand;
use game_core::map::GameMap;
use game_core::occupancy::{Holder, People, Wood};
use game_core::tribes::Owner;
use game_core::unit::{UnitId, UnitKind};
use game_core::vehicle::VehicleId;
use pop3_format::catalog::{
    DISMANTLE_BUTTON, EFFECT_SPRITE_FILE, REBUILD_BUTTON, TOOLTIP_WOOD_PER_LINE,
    TOOLTIP_WOOD_SPRITE, UNIT_FIGURES, UNLOAD_BUTTON,
};
use pop3_format::{Sprite, SpriteBank};
use std::collections::HashMap;

/// Generated icon size in pixels, drawn 1.5 times bigger in a slot.
pub const ICON_W: usize = 12;
pub const ICON_H: usize = 16;
/// A slot's size in pixels on screen: an original figure is drawn 1:1 in it.
const SLOT_W: usize = 18;
const SLOT_H: usize = 24;
/// A piece of wood's slot, drawn 1:1, 1 pixel apart; the lines of wood touch.
const WOOD_W: usize = 16;
const WOOD_H: usize = 15;
/// A row wraps after this many slots, a row of `EIGHTS` after 8.
const LINE: usize = 10;
const EIGHTS: usize = 16;
/// Seconds the tooltip stays once neither its building nor itself has the cursor, to cross the gap.
pub const GRACE_SECS: f32 = 0.3;
/// Pixels between the top of the building and the tooltip.
const ABOVE: f32 = 8.0;
/// Further up for a person, whose health bar is at the anchor.
const OVER_HEALTH_BAR: f32 = 8.0;
/// Height of the arrow over a selected unit's slot, in pixels on screen.
const ARROW_H: f32 = 6.0;

/// What a slot shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    /// A unit of this kind, in its tribe's colour.
    Unit {
        kind: UnitKind,
        tribe: Owner,
    },
    /// An empty place for a unit of this kind (greyed).
    Placeholder(UnitKind),
    Wood,
    /// A piece of wood still missing (greyed).
    NoWood,
    /// What a person is ordered to do (None: nothing); whether a vehicle to board is a boat.
    Errand(Option<Errand>, bool),
    /// The arrow over a selected unit's slot.
    Selected,
    /// A swamp's kill, one of its own tally (`swamp::Swamp::processed`): a headstone.
    Tomb,
    /// A swamp's still-open slot, up to `game_core::swamp::SWAMP_NUM_PEOPLE` (greyed).
    TombPlaceholder,
}

/// What a tooltip is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// One of the player's people, asked about with a right click only: resting on one shows its health bar.
    Unit(UnitId),
    Building(BuildingId),
    Tree(usize),
    Totem(game_core::totem::TotemId),
    Vehicle(VehicleId),
    Swamp(game_core::id::Id<game_core::effect::Effect>),
    /// One of the player's camp fires, by id.
    Campfire(u32),
    /// A piece of wood on the ground, its index in `GameMap::wood`.
    Wood(usize),
    /// A cell in ashes.
    Ashes((i32, i32)),
    /// A cell not explored yet.
    Unexplored((i32, i32)),
}

/// One slot: its icon, the unit a click on it selects, and whether that unit is selected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot {
    pub icon: Icon,
    pub unit: Option<UnitId>,
    pub selected: bool,
}

/// A tooltip: text lines (the name first), then rows of slots.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TooltipModel {
    pub lines: Vec<String>,
    pub rows: Vec<Vec<Slot>>,
    pub bars: Vec<Bar>,
    /// The button at the top right.
    pub toggle: Option<Toggle>,
    /// The building whose picture stands before the name, with our own art.
    pub picture: Option<BuildingKind>,
}

impl TooltipModel {
    /// Whether `other` differs at most by its bars' fills and blinking, updated in place (`set_bars`)
    /// without drawing it again.
    pub fn same_layout(&self, other: &TooltipModel) -> bool {
        self.lines == other.lines
            && self.rows == other.rows
            && self.toggle == other.toggle
            && self.picture == other.picture
            && self
                .bars
                .iter()
                .map(|b| (b.kind, b.fine.is_some()))
                .eq(other.bars.iter().map(|b| (b.kind, b.fine.is_some())))
    }

    /// Whether `other` has the same lines, rows and slots (just possibly different icons/text/selection) and
    /// the same toggle, so it can be redrawn by updating the existing entities in place (`update_content`)
    /// instead of tearing the whole tooltip down and rebuilding it - the common case while something keeps
    /// changing (people walking in and out, wood arriving) on an otherwise steady hover.
    fn same_shape(&self, other: &TooltipModel) -> bool {
        self.lines.len() == other.lines.len()
            && self.toggle == other.toggle
            && self.picture == other.picture
            && self.rows.len() == other.rows.len()
            && self
                .rows
                .iter()
                .zip(&other.rows)
                .all(|(a, b)| a.len() == b.len())
    }
}

/// The bars of the tooltip shown, read every frame by its bars' parts.
#[derive(Resource, Default)]
struct ShownBars(Vec<Bar>);

/// A tooltip's button (tooltips.md "Dismantle toggle").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toggle {
    /// Dismantle the building `building` (id), or build it again when `on`.
    Dismantle { building: BuildingId, on: bool },
    /// Everyone aboard `vehicle` gets off; disabled (greyed, does nothing) while `can` is false: no ground to get
    /// off on (`GameMap::can_unload`).
    Unload { vehicle: VehicleId, can: bool },
}

impl Toggle {
    /// What a click sends; None while disabled.
    pub fn command(self) -> Option<game_core::command::Command> {
        use game_core::command::Command;
        let player = crate::units::PLAYER;
        match self {
            Toggle::Dismantle { building, on } => Some(Command::Dismantle {
                player,
                building,
                on: !on,
            }),
            Toggle::Unload { vehicle, can } => can.then_some(Command::Unload { player, vehicle }),
        }
    }

    /// Whether a click does something.
    pub fn enabled(self) -> bool {
        self.command().is_some()
    }

    /// Its sprites (normal, hovered, pressed) and its text without the original files.
    pub fn look(self) -> ([usize; 3], &'static str) {
        match self {
            Toggle::Dismantle { on: true, .. } => (REBUILD_BUTTON, t("rebuild")),
            Toggle::Dismantle { on: false, .. } => (DISMANTLE_BUTTON, t("dismantle")),
            Toggle::Unload { .. } => (UNLOAD_BUTTON, t("unload")),
        }
    }
}

/// What a bar measures; it sets its colour and where it stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarKind {
    /// Prayer progress of the player's tribe (pyramid, totem).
    Prayer,
    /// A house growing to its next size.
    Growth,
    /// A house making its next brave.
    Birth,
    /// What a training unit makes: its stored mana over the cost, over the mana layer (`Bar::fine`); a vehicle
    /// hut's work on its next vehicle.
    Training,
    /// A person's life, across the top.
    Life,
}

impl BarKind {
    /// Horizontal across the top of the tooltip (training, life), else vertical on its left.
    pub fn horizontal(self) -> bool {
        matches!(self, BarKind::Training | BarKind::Life)
    }

    pub fn color(self) -> Color {
        match self {
            BarKind::Prayer => Color::srgb(0.95, 0.8, 0.3),
            BarKind::Growth => Color::srgb(0.85, 0.25, 0.2),
            BarKind::Birth | BarKind::Life => Color::srgb(0.3, 0.8, 0.3),
            BarKind::Training => crate::progress_bar::FILL,
        }
    }
}

/// A progress bar: `fill` in thousandths, blinking while `blocked`. `fine` (value, max) draws the
/// original's finer layer under the fill (`progress_bar::fine_fill`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bar {
    pub kind: BarKind,
    pub fill: u16,
    pub blocked: bool,
    pub fine: Option<(u32, u32)>,
}

/// How many slots each line of a row of `n` holds: lines of 10, but a row of 16 as two of 8, and wood 4 to a line.
pub fn line_lengths(n: usize, wood: bool) -> Vec<usize> {
    let width = if wood {
        TOOLTIP_WOOD_PER_LINE
    } else if n == EIGHTS {
        8
    } else {
        LINE
    };
    (0..n.div_ceil(width))
        .map(|k| width.min(n - k * width))
        .collect()
}

/// A people row: the filled places with their unit's icon (a click selects it, marked when among
/// `selected`), the others with `placeholder`.
pub fn people_row(
    map: &GameMap,
    people: &People,
    placeholder: UnitKind,
    selected: &[UnitId],
) -> Vec<Slot> {
    let filled = people
        .filled
        .iter()
        .filter_map(|id| map.units.iter().find(|u| u.id == *id))
        .map(|u| Slot {
            icon: Icon::Unit {
                kind: u.kind,
                tribe: u.owner,
            },
            unit: Some(u.id),
            selected: selected.contains(&u.id),
        });
    let empty = std::iter::repeat_n(
        Slot {
            icon: Icon::Placeholder(placeholder),
            unit: None,
            selected: false,
        },
        people.capacity as usize - people.filled.len(),
    );
    filled.chain(empty).collect()
}

pub fn wood_row(wood: Wood) -> Vec<Slot> {
    let slot = |icon| Slot {
        icon,
        unit: None,
        selected: false,
    };
    std::iter::repeat_n(slot(Icon::Wood), wood.filled as usize)
        .chain(std::iter::repeat_n(
            slot(Icon::NoWood),
            (wood.capacity - wood.filled) as usize,
        ))
        .collect()
}

fn reward_name(reward: Reward) -> String {
    match reward {
        Reward::Spell(kind) => t_name(&kind.name()),
        Reward::Building(kind) => t_name(&kind.name()),
        Reward::OneShotBuilding(kind) => {
            t_with("reward-built-once", [("what", t_name(&kind.name()).into())])
        }
        Reward::OneShot(kind) => t_with("reward-one-cast", [("what", t_name(&kind.name()).into())]),
        Reward::Mana(n) => t_with("reward-mana", [("n", n.to_string().into())]),
        Reward::RevealFog { .. } => t("reward-fog").to_string(),
        Reward::Cast(spell) => spell
            .kind()
            .map_or_else(|| t("reward-cast").to_string(), |k| t_name(k.name())),
        Reward::RaiseIsland => t("reward-island").to_string(),
        Reward::Teleport { .. } => t("reward-teleport").to_string(),
        Reward::WakeTotem { .. } => t("reward-totem").to_string(),
        Reward::Person { .. } => t("reward-person").to_string(),
        Reward::PlaceBuilding { kind, .. } => t_name(&kind.name()),
        Reward::Vehicle { .. } => t("reward-vehicle").to_string(),
        Reward::StatueAngel { .. } => t("reward-angels").to_string(),
        Reward::FillSpells => t("reward-spells").to_string(),
        Reward::BurnCell { .. } => t("reward-fire").to_string(),
        Reward::Smoke { .. } => t("reward-smoke").to_string(),
        Reward::Explosion { .. } => t("reward-explosion").to_string(),
        Reward::Unhandled { .. } => t("reward-unknown").to_string(),
    }
}

/// Building `i`'s tooltip: its name; a pyramid also what it teaches (until granted) and its shaman
/// place; the player's buildings that take wood their people and wood rows; other tribes' buildings
/// their name only, and a drum tower once `revealed` (clicked) who is in it, not selectable. People among
/// `selected` are marked.
pub fn building_model(
    map: &GameMap,
    i: usize,
    selected: &[UnitId],
    revealed: bool,
) -> TooltipModel {
    let b = &map.buildings[i];
    let mut model = TooltipModel {
        lines: vec![t_name(&b.kind.name())],
        picture: Some(b.kind),
        ..default()
    };
    let holder = Holder::Building(i);
    if let Some(vault) = b.vault {
        if let Some(reward) = vault.reward.filter(|_| !vault.is_spent()) {
            model
                .lines
                .push(t_with("teaches", [("what", reward_name(reward).into())]));
        }
        model.rows.extend(
            map.people_slots(holder)
                .map(|p| people_row(map, &p, UnitKind::Shaman, selected)),
        );
        if let game_core::vault::VaultPhase::Praying { .. } = vault.phase {
            model.bars.push(Bar {
                kind: BarKind::Prayer,
                fill: vault.progress_permille(),
                blocked: false,
                fine: None,
            });
        }
        return model;
    }
    if b.owner != crate::units::PLAYER {
        if revealed && b.kind == BuildingKind::DrumTower {
            let unselectable = |row: Vec<Slot>| {
                row.into_iter()
                    .map(|s| Slot {
                        unit: None,
                        selected: false,
                        ..s
                    })
                    .collect()
            };
            model.rows.extend(
                map.people_slots(holder)
                    .map(|p| unselectable(people_row(map, &p, UnitKind::Brave, &[]))),
            );
        }
        return model;
    }
    if b.cost == 0 {
        return model;
    }
    model.rows.extend(
        map.people_slots(holder)
            .map(|p| people_row(map, &p, UnitKind::Brave, selected)),
    );
    model.rows.extend(map.wood_slots(holder).map(wood_row));
    model.toggle = b.flat.then_some(Toggle::Dismantle {
        building: b.id,
        on: b.dismantling,
    });
    if b.no_wood_nearby && map.hut_grow_target(b).is_some() {
        model.lines.push(t("no-wood").into());
    }
    model.bars.extend(map.hut_breed_target(b).map(|target| Bar {
        kind: BarKind::Birth,
        fill: (b.breed.min(target) as u32 * game_core::vault::FULL as u32 / target.max(1) as u32)
            as u16,
        blocked: false,
        fine: None,
    }));
    model.bars.extend(map.hut_grow_target(b).map(|target| Bar {
        kind: BarKind::Growth,
        fill: (b.grow.min(target) as u32 * game_core::vault::FULL as u32 / target.max(1) as u32)
            as u16,
        blocked: false,
        fine: None,
    }));
    model.bars.extend(map.production(i).map(|p| Bar {
        kind: BarKind::Training,
        fill: (p.stored.min(p.cost) as u32 * game_core::vault::FULL as u32 / p.cost as u32) as u16,
        blocked: p.short,
        fine: Some((p.stored as u32, p.cost as u32)),
    }));
    model
        .bars
        .extend(map.launch_progress(i).map(|(there, of)| Bar {
            kind: BarKind::Training,
            fill: (there as u32 * game_core::vault::FULL as u32 / of.max(1) as u32) as u16,
            blocked: false,
            fine: None,
        }));
    model
}

/// A vehicle's tooltip: its name, and for the player's own its seats (who is aboard, a click selects one) and the
/// unload button.
pub fn vehicle_model(map: &GameMap, id: VehicleId, selected: &[UnitId]) -> Option<TooltipModel> {
    let v = map.vehicle(id)?;
    let mut model = TooltipModel {
        lines: vec![t_name(v.kind.name())],
        ..default()
    };
    if v.commander() == crate::units::PLAYER {
        model.rows.extend(
            map.people_slots(Holder::Vehicle(id))
                .map(|p| people_row(map, &p, UnitKind::Brave, selected)),
        );
        model.toggle = (!v.passengers.is_empty()).then(|| Toggle::Unload {
            vehicle: id,
            can: map.can_unload(id),
        });
    }
    Some(model)
}

/// A tree's tooltip: its name and its current wood (none for a tree without wood).
pub fn tree_model(map: &GameMap, i: usize) -> Option<TooltipModel> {
    map.wood_slots(Holder::Tree(i)).map(|wood| TooltipModel {
        lines: vec![t("tree").to_string()],
        rows: vec![wood_row(wood)],
        ..default()
    })
}

/// A totem's tooltip: its name and its places for prayers (`Totem::prayers`, brave shapes, or the
/// shaman's for those only she prays at), filled by those counted; never its reward.
pub fn totem_model(
    map: &GameMap,
    id: game_core::totem::TotemId,
    selected: &[UnitId],
) -> Option<TooltipModel> {
    let i = map.totem_index(id)?;
    let totem = &map.totems[i];
    let placeholder = if totem.shaman_only {
        UnitKind::Shaman
    } else {
        UnitKind::Brave
    };
    let rows = map
        .people_slots(Holder::Totem(i))
        .map(|p| people_row(map, &p, placeholder, selected))
        .into_iter()
        .collect();
    let fill = (totem.gauges[crate::units::PLAYER as usize] as u64 * game_core::vault::FULL as u64
        / totem.full().max(1) as u64) as u16;
    let bars = if totem.is_exhausted() {
        Vec::new()
    } else {
        vec![Bar {
            kind: BarKind::Prayer,
            fill,
            blocked: false,
            fine: None,
        }]
    };
    Some(TooltipModel {
        picture: None,
        lines: vec![t_name(totem.kind.name())],
        rows,
        bars,
        toggle: None,
    })
}

/// A swamp's tooltip, the player's own only: how many it has killed so far (`swamp::Swamp::processed`) out of
/// its own cap (`game_core::swamp::SWAMP_NUM_PEOPLE`), a headstone per kill and a placeholder per slot still
/// open.
pub fn swamp_model(
    map: &GameMap,
    id: game_core::id::Id<game_core::effect::Effect>,
) -> Option<TooltipModel> {
    let e = map.effects.get(id)?;
    let game_core::effect::EffectKind::Swamp(swamp) = &e.kind else {
        return None;
    };
    if e.owner != crate::units::PLAYER {
        return None;
    }
    let cap = game_core::swamp::SWAMP_NUM_PEOPLE;
    let processed = swamp.processed.min(cap);
    let row = (0..cap)
        .map(|k| Slot {
            icon: if k < processed {
                Icon::Tomb
            } else {
                Icon::TombPlaceholder
            },
            unit: None,
            selected: false,
        })
        .collect();
    Some(TooltipModel {
        lines: vec![t_with(
            "swamp-dead",
            [("n", processed.into()), ("cap", cap.into())],
        )],
        rows: vec![row],
        ..default()
    })
}

/// A camp fire's tooltip, the player's own only: its name and the people guarding it or on their way (`Unit::campfire`),
/// one slot each, which a click adds to the selection.
pub fn campfire_model(map: &GameMap, id: u32, selected: &[UnitId]) -> Option<TooltipModel> {
    let fire = map.campfires.iter().find(|f| f.id == id)?;
    if fire.owner != Owner::Tribe(crate::units::PLAYER) {
        return None;
    }
    let guards: Vec<Slot> = map
        .units
        .iter()
        .filter(|u| u.owner == fire.owner && u.is_alive() && u.campfire() == Some(fire.centre()))
        .map(|u| Slot {
            icon: Icon::Unit {
                kind: u.kind,
                tribe: u.owner,
            },
            unit: Some(u.id),
            selected: selected.contains(&u.id),
        })
        .collect();
    Some(TooltipModel {
        lines: vec![t("camp-fire").to_string()],
        rows: if guards.is_empty() {
            Vec::new()
        } else {
            vec![guards]
        },
        ..default()
    })
}

/// What a right click tells of one of the player's people, the others telling nothing (rev/ui.md "Right-click query"
/// [exe]): no text, its life across the top, then an icon for the order it is carrying out and each one waiting.
pub fn unit_model(map: &GameMap, id: UnitId) -> Option<TooltipModel> {
    let u = map
        .unit(id)
        .filter(|u| u.owner == Owner::Tribe(crate::units::PLAYER))?;
    let icon = |errand: Option<Errand>| {
        let boat = matches!(errand, Some(Errand::Board(v))
            if map.vehicle(v).is_some_and(|v| v.kind == game_core::vehicle::VehicleKind::Boat));
        Slot {
            icon: Icon::Errand(errand, boat),
            unit: None,
            selected: false,
        }
    };
    let mut row: Vec<Slot> = map.errands(u).into_iter().map(|e| icon(Some(e))).collect();
    if row.is_empty() {
        row.push(icon(None));
    }
    let full = game_core::vault::FULL as u32;
    let life = u.health.current() as u32 * full / u.health.max().max(1) as u32;
    Some(TooltipModel {
        rows: vec![row],
        bars: vec![Bar {
            kind: BarKind::Life,
            fill: life as u16,
            blocked: false,
            fine: None,
        }],
        ..default()
    })
}

/// A piece of wood on the ground's tooltip: its name only (docs/specs/tooltips.md "Per target").
pub fn wood_model() -> TooltipModel {
    TooltipModel {
        lines: vec![t("wood").to_string()],
        ..default()
    }
}

/// What `target` shows; None when it has nothing to show.
/// Whether the thing `target` points at is still on `map` (it may have been removed, or the map replaced).
pub fn exists(map: &GameMap, target: Target) -> bool {
    match target {
        Target::Unit(id) => map
            .unit(id)
            .is_some_and(|u| u.is_alive() && !crate::units::unseen(map, u)),
        Target::Building(id) => map.building(id).is_some(),
        Target::Tree(i) => i < map.trees.len(),
        Target::Totem(id) => map.totem(id).is_some_and(|t| !t.is_gone()),
        Target::Vehicle(id) => map.vehicle(id).is_some(),
        Target::Swamp(id) => map.effects.contains(id),
        Target::Campfire(id) => map.campfires.iter().any(|f| f.id == id),
        Target::Wood(i) => i < map.wood.len(),
        Target::Ashes(cell) => !map.ashes.buildable(cell),
        Target::Unexplored((x, z)) => {
            crate::fog::hidden_at(map, Vec2::new(x as f32 + 0.5, z as f32 + 0.5))
        }
    }
}

fn model_of(
    map: &GameMap,
    target: Target,
    selected: &[UnitId],
    revealed: bool,
) -> Option<TooltipModel> {
    match target {
        Target::Unit(id) => unit_model(map, id),
        Target::Building(id) => Some(building_model(
            map,
            map.building_index(id)?,
            selected,
            revealed,
        )),
        Target::Tree(i) => tree_model(map, i),
        Target::Totem(id) => totem_model(map, id, selected),
        Target::Vehicle(id) => vehicle_model(map, id, selected),
        Target::Swamp(id) => swamp_model(map, id),
        Target::Campfire(id) => campfire_model(map, id, selected),
        Target::Wood(_) => Some(wood_model()),
        Target::Ashes(_) => Some(TooltipModel {
            lines: vec![t("ashes").to_string(), t("ashes-about").to_string()],
            ..default()
        }),
        Target::Unexplored(_) => Some(TooltipModel {
            lines: vec![t("refused-fog").to_string()],
            ..default()
        }),
    }
}

/// Which tooltip shows, from the one `shown`, the thing under the cursor (`hovered`, `rested` on long
/// enough or right-clicked), whether the cursor is on the tooltip, and for how long (`lost_for`)
/// neither has it. A shown tooltip stays while the cursor is on its thing or on it, and `GRACE_SECS`
/// after.
pub fn sticky<T: Copy + PartialEq>(
    shown: Option<T>,
    hovered: Option<T>,
    rested: bool,
    over_tooltip: bool,
    lost_for: f32,
) -> Option<T> {
    if over_tooltip || (shown.is_some() && hovered == shown) {
        return shown;
    }
    match hovered {
        Some(h) if rested => Some(h),
        _ if hovered.is_none() && lost_for < GRACE_SECS => shown,
        _ => None,
    }
}

fn rgba(c: Color, alpha: u8) -> [u8; 4] {
    let s = c.to_srgba();
    [
        (s.red * 255.0) as u8,
        (s.green * 255.0) as u8,
        (s.blue * 255.0) as u8,
        alpha,
    ]
}

/// The original's sprite for an order (`EFFECT_SPRITE_FILE`; rev/ui.md "Right-click query" [exe]).
fn errand_sprite(errand: Option<Errand>, boat: bool) -> usize {
    match errand {
        None => 39,
        Some(Errand::Move) => 25,
        Some(Errand::Attack) => 26,
        Some(Errand::Enter) => 27,
        Some(Errand::Gather) => 28,
        Some(Errand::Arson) => 29,
        Some(Errand::Work) => 30,
        Some(Errand::Board(_)) => 31 + boat as usize,
        Some(Errand::Pray) => 34,
        Some(Errand::Disguise) => 35,
        Some(Errand::Guard) => 36,
    }
}

/// Our own order icons, `ICON_W` a side and white on nothing, centred in `ICON_W` x `ICON_H`: `#` drawn, one line a row.
fn errand_shape(errand: Option<Errand>) -> [&'static str; ICON_W] {
    match errand {
        // Nothing: a dash.
        None => [
            "",
            "",
            "",
            "",
            "",
            "..########",
            "..########",
            "",
            "",
            "",
            "",
            "",
        ],
        // An arrow.
        Some(Errand::Move) => [
            "",
            "",
            "......##",
            "......###",
            ".########",
            ".#########",
            ".#########",
            ".########",
            "......###",
            "......##",
            "",
            "",
        ],
        // A sword.
        Some(Errand::Attack) => [
            ".........###",
            "........####",
            ".......####.",
            "......####..",
            ".....####...",
            "##..####....",
            "###.###.....",
            ".#####......",
            "..###.......",
            ".######.....",
            "###..##.....",
            "##..........",
        ],
        // A house, its door open.
        Some(Errand::Enter) => [
            "",
            ".....##",
            "....####",
            "...######",
            "..########",
            ".##########",
            "..########",
            "..###..###",
            "..###..###",
            "..###..###",
            "..###..###",
            "",
        ],
        // An axe.
        Some(Errand::Gather) => [
            "", "...##.##", "..######", ".#######", ".#######", "..######", "...##.##", "......##",
            "......##", "......##", "......##", "......##",
        ],
        // A flame.
        Some(Errand::Arson) => [
            "",
            ".....#",
            ".....##",
            "....###",
            "...####.#",
            "..#####.##",
            "..########",
            "..###.####",
            "..##...###",
            "..##...##",
            "...##.##",
            "....###",
        ],
        // A hammer.
        Some(Errand::Work) => [
            "",
            "..#######",
            "..########",
            "..########",
            "..#######",
            ".....##",
            ".....##",
            ".....##",
            ".....##",
            ".....##",
            ".....##",
            ".....##",
        ],
        // A boat under sail.
        Some(Errand::Board(_)) => [
            "",
            ".....#",
            ".....##",
            ".....###",
            ".....####",
            ".....#####",
            ".....#",
            "###########",
            ".#########",
            "..#######",
            "",
            "",
        ],
        // A star, the vault's and the totems' gift.
        Some(Errand::Pray) => [
            "",
            ".....##",
            ".....##",
            "....####",
            "############",
            ".##########",
            "..########",
            "..########",
            ".####..####",
            ".##......##",
            "",
            "",
        ],
        // A mask.
        Some(Errand::Disguise) => [
            "",
            "",
            "##........##",
            "############",
            "############",
            "##..####..##",
            "##...##...##",
            ".####..####",
            "..##....##",
            "",
            "",
            "",
        ],
        // A shield.
        Some(Errand::Guard) => [
            "",
            ".##########",
            ".##########",
            ".####..####",
            ".####..####",
            ".##......##",
            ".##......##",
            "..###..###",
            "..###..###",
            "...######",
            "....####",
            ".....##",
        ],
    }
}

fn errand_pixels(errand: Option<Errand>) -> Vec<u8> {
    let mut px = vec![0u8; ICON_W * ICON_H * 4];
    let top = (ICON_H - ICON_W) / 2;
    for (y, line) in errand_shape(errand).iter().enumerate() {
        for (x, _) in line.bytes().enumerate().filter(|&(_, b)| b == b'#') {
            px[((y + top) * ICON_W + x) * 4..][..4].copy_from_slice(&[240, 228, 196, 255]);
        }
    }
    px
}

/// The icon's pixels, `ICON_W` x `ICON_H` RGBA rows from the top (`WOOD_W` x `WOOD_H` for wood): a person
/// (head, body, legs) shaped by kind (a staff for the shaman, broad shoulders for warriors, a robe for
/// preachers, a flame for firewarriors), or a log.
pub fn icon_pixels(icon: Icon) -> Vec<u8> {
    const GREY: [u8; 4] = [150, 150, 150, 150];
    let mut px = vec![0u8; ICON_W * ICON_H * 4];
    let mut put = |x: usize, y: usize, c: [u8; 4]| {
        if x < ICON_W && y < ICON_H {
            px[(y * ICON_W + x) * 4..][..4].copy_from_slice(&c);
        }
    };
    let (kind, body) = match icon {
        Icon::Selected => {
            for y in 0..4 {
                for x in 3 + y..9 - y {
                    put(x, y + 12, [255, 230, 120, 255]);
                }
            }
            return px;
        }
        Icon::Tomb | Icon::TombPlaceholder => {
            // A dead tribesperson's stone stands pale and solid; a slot still open is barely a shadow of one.
            let stone = if icon == Icon::Tomb {
                [205, 205, 210, 255]
            } else {
                [90, 90, 95, 70]
            };
            // A small headstone: a rounded top widening into a straight-sided body, on a mound of earth.
            for y in 3..14 {
                let half = if y < 6 { 2 + (y - 3) } else { 4 };
                for x in 6usize.saturating_sub(half)..(6 + half).min(ICON_W) {
                    put(x, y, stone);
                }
            }
            for y in 14..16 {
                for x in 1..11 {
                    put(x, y, stone);
                }
            }
            return px;
        }
        Icon::Wood | Icon::NoWood => {
            let (bark, ring) = if icon == Icon::Wood {
                ([120, 74, 36, 255], [196, 150, 90, 255])
            } else {
                (GREY, GREY)
            };
            let mut px = vec![0u8; WOOD_W * WOOD_H * 4];
            for y in 5..11 {
                for x in 2..15 {
                    px[(y * WOOD_W + x) * 4..][..4].copy_from_slice(&if x >= 12 {
                        ring
                    } else {
                        bark
                    });
                }
            }
            return px;
        }
        Icon::Errand(errand, _) => return errand_pixels(errand),
        Icon::Unit { kind, tribe } => (kind, rgba(crate::sites::tribe_color(tribe), 255)),
        Icon::Placeholder(kind) => (kind, GREY),
    };
    let skin = if matches!(icon, Icon::Placeholder(_)) {
        GREY
    } else {
        [222, 172, 128, 255]
    };
    for y in 1..5 {
        for x in 4..8 {
            if !((y == 1 || y == 4) && (x == 4 || x == 7)) {
                put(x, y, skin);
            }
        }
    }
    let (shoulders, hem) = match kind {
        UnitKind::Warrior => (5, 3),
        UnitKind::Preacher | UnitKind::Shaman => (3, 4),
        UnitKind::Spy => (2, 2),
        _ => (3, 3),
    };
    for y in 5..12 {
        let half = if y < 8 { shoulders } else { hem };
        for x in 6usize.saturating_sub(half)..(6 + half).min(ICON_W) {
            put(x, y, body);
        }
    }
    let legs = if matches!(kind, UnitKind::Preacher | UnitKind::Shaman) {
        12..14
    } else {
        12..16
    };
    for y in legs {
        for x in [4, 5, 7, 8] {
            put(x, y, body);
        }
    }
    if kind == UnitKind::Shaman {
        for y in 0..16 {
            put(
                10,
                y,
                if matches!(icon, Icon::Placeholder(_)) {
                    GREY
                } else {
                    [150, 110, 60, 255]
                },
            );
        }
    }
    if kind == UnitKind::Firewarrior && !matches!(icon, Icon::Placeholder(_)) {
        put(6, 0, [255, 140, 30, 255]);
    }
    px
}

/// The original teal figure of `kind` in `UNIT_FIGURES`; None for wildmen.
pub fn figure_sprite(kind: UnitKind) -> Option<usize> {
    let k = match kind {
        UnitKind::Brave => 0,
        UnitKind::Warrior => 1,
        UnitKind::Preacher => 2,
        UnitKind::Spy => 3,
        UnitKind::Firewarrior => 4,
        UnitKind::Shaman => 5,
        UnitKind::Wildman => return None,
        UnitKind::AngelOfDeath => return None,
    };
    Some(UNIT_FIGURES.start() + k)
}

/// A sprite's pixels, `w` x `h` RGBA rows, standing at the bottom centre; greyed (its lightness, half
/// seen through) for an empty place.
pub fn sprite_pixels(
    sprite: &Sprite,
    palette: &[[u8; 3]],
    greyed: bool,
    (w, h): (usize, usize),
) -> Vec<u8> {
    let mut px = vec![0u8; w * h * 4];
    let (dx, dy) = (
        w.saturating_sub(sprite.width) / 2,
        h.saturating_sub(sprite.height),
    );
    for (i, p) in sprite.pixels.iter().enumerate() {
        let (x, y) = (i % sprite.width + dx, i / sprite.width + dy);
        let Some(&[r, g, b]) = p.and_then(|p| palette.get(p as usize)) else {
            continue;
        };
        if x >= w || y >= h {
            continue;
        }
        let grey = ((r as u16 * 3 + g as u16 * 6 + b as u16) / 10) as u8;
        px[(y * w + x) * 4..][..4].copy_from_slice(&if greyed {
            [grey, grey, grey, 150]
        } else {
            [r, g, b, 255]
        });
    }
    px
}

pub(crate) fn pixel_image(w: usize, h: usize, px: Vec<u8>) -> Image {
    let mut image = Image::new(
        Extent3d {
            width: w as u32,
            height: h as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        px,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        mag_filter: ImageFilterMode::Nearest,
        min_filter: ImageFilterMode::Nearest,
        ..default()
    });
    image
}

/// Icon images, made the first time each is shown, and the original effect sprites (`hfx0-0.dat`,
/// teal figures, panel icons) with their palette when allowed: shared by the tooltip and the panel.
#[derive(Resource, Default)]
pub struct IconImages {
    made: HashMap<Icon, Handle<Image>>,
    sprites: HashMap<usize, Handle<Image>>,
    frames: HashMap<(crate::hud::frames::FrameSet, usize, usize), Handle<Image>>,
    original: Option<(SpriteBank, Vec<[u8; 3]>)>,
}

pub(crate) fn load_sprites(levels: Res<LevelList>, mut icons: ResMut<IconImages>) {
    if !levels.original_art {
        return;
    }
    let load = || -> Result<_, pop3_format::LevelError> {
        Ok((
            SpriteBank::load(&levels.data_dir, EFFECT_SPRITE_FILE)?,
            pop3_format::Theme::load(&levels.data_dir, 0)?.palette,
        ))
    };
    icons.original = load()
        .map_err(|e| warn!("original panel sprites: {e}"))
        .ok();
    icons.made.clear();
    icons.sprites.clear();
    icons.frames.clear();
}

impl IconImages {
    /// Whether the original sprites are there.
    pub fn original(&self) -> bool {
        self.original.is_some()
    }

    /// The icon's pixels and size: the original figure for a person or log for wood when loaded, else the generated icon.
    fn pixels(&self, icon: Icon) -> (usize, usize, Vec<u8>) {
        if let Icon::Wood | Icon::NoWood = icon {
            let log = self.original.as_ref().and_then(|(bank, palette)| {
                Some(sprite_pixels(
                    bank.sprites.get(TOOLTIP_WOOD_SPRITE)?,
                    palette,
                    icon == Icon::NoWood,
                    (WOOD_W, WOOD_H),
                ))
            });
            return (WOOD_W, WOOD_H, log.unwrap_or_else(|| icon_pixels(icon)));
        }
        if let (Icon::Errand(errand, boat), Some((bank, palette))) = (icon, &self.original)
            && let Some(s) = bank.sprites.get(errand_sprite(errand, boat))
        {
            let px = sprite_pixels(s, palette, false, (s.width, s.height));
            return (s.width, s.height, px);
        }
        let person = match icon {
            Icon::Unit { kind, .. } => Some((kind, false)),
            Icon::Placeholder(kind) => Some((kind, true)),
            _ => None,
        };
        let figure = person.and_then(|(kind, greyed)| {
            let (bank, palette) = self.original.as_ref()?;
            Some(sprite_pixels(
                bank.sprites.get(figure_sprite(kind)?)?,
                palette,
                greyed,
                (SLOT_W, SLOT_H),
            ))
        });
        figure.map_or_else(
            || (ICON_W, ICON_H, icon_pixels(icon)),
            |px| (SLOT_W, SLOT_H, px),
        )
    }

    pub fn get(&mut self, icon: Icon, images: &mut Assets<Image>) -> Handle<Image> {
        if let Some(h) = self.made.get(&icon) {
            return h.clone();
        }
        let (w, h, px) = self.pixels(icon);
        let handle = images.add(pixel_image(w, h, px));
        self.made.insert(icon, handle.clone());
        handle
    }

    /// The original panel's frame `set` composed at `w` x `h` (640x480 units), None without the original files.
    pub fn frame(
        &mut self,
        set: crate::hud::frames::FrameSet,
        w: usize,
        h: usize,
        images: &mut Assets<Image>,
    ) -> Option<Handle<Image>> {
        if let Some(h) = self.frames.get(&(set, w, h)) {
            return Some(h.clone());
        }
        let (bank, palette) = self.original.as_ref()?;
        let img = crate::hud::frames::compose(set, &bank.sprites, palette, w, h)?;
        let handle = images.add(pixel_image(img.w, img.h, img.px));
        self.frames.insert((set, w, h), handle.clone());
        Some(handle)
    }

    /// The original palette's colour `index`, None without the original files.
    pub fn palette_color(&self, index: usize) -> Option<Color> {
        let [r, g, b] = *self.original.as_ref()?.1.get(index)?;
        Some(Color::srgb_u8(r, g, b))
    }

    /// The original palette's entry nearest `rgb`, as the original picks its UI colours (rev/menus.md
    /// "Encyclopaedia"); None without the original files.
    pub fn nearest_color(&self, rgb: [u8; 3]) -> Option<Color> {
        let palette = &self.original.as_ref()?.1;
        self.palette_color(pop3_format::theme::nearest_entry(palette, rgb))
    }

    /// The original palette's colours, None without the original files.
    pub fn palette(&self) -> Option<&[[u8; 3]]> {
        Some(&self.original.as_ref()?.1)
    }

    /// Original effect sprite `index` at its own size, None without the original files.
    pub fn sprite(
        &mut self,
        index: usize,
        images: &mut Assets<Image>,
    ) -> Option<(Handle<Image>, Vec2)> {
        let (bank, palette) = self.original.as_ref()?;
        let sprite = bank.sprites.get(index)?;
        let size = Vec2::new(sprite.width as f32, sprite.height as f32);
        let handle = match self.sprites.get(&index) {
            Some(h) => h.clone(),
            None => {
                let h = images.add(pixel_image(
                    sprite.width,
                    sprite.height,
                    sprite_pixels(sprite, palette, false, (sprite.width, sprite.height)),
                ));
                self.sprites.insert(index, h.clone());
                h
            }
        };
        Some((handle, size))
    }
}

/// The tooltip's box.
#[derive(Component)]
struct TooltipBox;

/// A person's slot: a click selects this unit.
#[derive(Component)]
struct SlotUnit(UnitId);

/// A tooltip text line, its index into `TooltipModel::lines` - lets `update_content` set its text in place.
#[derive(Component)]
struct TooltipLine(usize);

/// A slot's icon, its `(row, slot)` index into `TooltipModel::rows` - lets `update_content` swap its image
/// and its `SlotUnit` in place.
#[derive(Component)]
struct TooltipIcon(usize, usize);

/// A people slot's arrow cell (its selected marker, always present to keep the row from shifting), its
/// `(row, slot)` index - lets `update_content` add or remove the arrow image in place.
#[derive(Component)]
struct TooltipArrow(usize, usize);

/// What the tooltip shows (`revealed`: clicked, see `building_model`), since when the cursor is on the
/// thing under it (and whether it was clicked), and since when the shown thing and the tooltip lost the cursor.
#[derive(Default)]
struct TooltipState {
    shown: Option<Target>,
    revealed: bool,
    model: Option<TooltipModel>,
    hovered_since: (Option<Target>, f32, bool),
    lost_at: Option<f32>,
    /// Dev: `QUERY=1`, a right click on what `HOVER` holds, for a shot.
    forced: Option<bool>,
}

/// The option that keeps every tooltip away, the world's and the panel's (the flyby's own still show).
#[derive(Resource, Default, Clone, Copy, Debug)]
pub struct TooltipsOff(pub bool);

pub struct TooltipPlugin;

impl Plugin for TooltipPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<IconImages>()
            .init_resource::<TooltipsOff>()
            .init_resource::<ShownBars>()
            .add_systems(PreStartup, load_sprites)
            .add_systems(Startup, spawn_tooltip)
            .add_systems(
                Update,
                (
                    show_tooltip.after(crate::hover::HoverSystems),
                    select_from_slot,
                    press_toggle,
                    set_bars.before(crate::progress_bar::DrawBars),
                )
                    .in_set(crate::menu::Gameplay),
            );
    }
}

fn spawn_tooltip(mut commands: Commands) {
    commands.spawn((
        TooltipBox,
        Interaction::default(),
        BackgroundColor(Color::srgba(0.1, 0.07, 0.03, 0.85)),
        Node {
            position_type: PositionType::Absolute,
            flex_direction: FlexDirection::Column,
            row_gap: px(3),
            padding: UiRect::axes(px(6), px(4)),
            ..default()
        },
        GlobalZIndex(i32::MAX - 1),
        Visibility::Hidden,
    ));
}

/// The tooltip of the building or tree under the cursor once rested on for `HOVER_SECS`, or at once on a right or
/// left click with nothing selected: the original's right-click query (with a selection, a right click only
/// deselects, `selection`); a click also reveals who is in another tribe's building,
/// above it, kept while the cursor is on it or on the tooltip (`sticky`). Its content is kept up to date as its
/// model changes: a bars-only change updates them in place (`set_bars`); a same-shape change (a different
/// occupant, a wood pile filling, a selection) redraws the existing lines/icons/arrows in place
/// (`update_content`), never hidden; only a genuine shape change (a different number of lines/rows/slots, or
/// its toggle) tears the tooltip down and rebuilds it (hidden that one frame, until laid out at its new size).
#[allow(clippy::too_many_arguments)]
fn show_tooltip(
    mut commands: Commands,
    time: Res<Time>,
    mouse: Res<ButtonInput<MouseButton>>,
    map: Res<CurrentMap>,
    (hovered, spell, sim_now, off): (
        Res<crate::hover::Hovered>,
        Res<crate::hud::spells::SelectedSpell>,
        Res<crate::sim_time::SimNow>,
        Res<TooltipsOff>,
    ),
    heights: Res<ModelHeights>,
    cams: Query<(&Camera, &GlobalTransform), With<GameCamera>>,
    views: Query<(&BuildingView, &GlobalTransform)>,
    trees: Query<(&TreeView, &GlobalTransform, &Children)>,
    tree_models: Query<&TreeModel>,
    totems: Query<(&crate::totems::TotemView, &GlobalTransform)>,
    selection: Res<Selection>,
    mut state: Local<TooltipState>,
    (mut icons, mut images, mut shown_bars, mut lines, mut icon_slots, mut arrows): (
        ResMut<IconImages>,
        ResMut<Assets<Image>>,
        ResMut<ShownBars>,
        Query<(&TooltipLine, &mut Text)>,
        Query<(Entity, &TooltipIcon, &mut ImageNode, Option<&SlotUnit>), Without<TooltipArrow>>,
        Query<(Entity, &TooltipArrow, Option<&ImageNode>)>,
    ),
    mut tooltip: Query<
        (
            Entity,
            &Interaction,
            &ComputedNode,
            &mut Node,
            &mut Visibility,
        ),
        With<TooltipBox>,
    >,
    (vehicles, curve, swamps, fires, woods, rig, people, assets, sizes): (
        Query<(&crate::views::ViewOf, &GlobalTransform), With<crate::vehicles::VehicleView>>,
        Res<crate::camera::CurveParamsRes>,
        Query<(&crate::swamp::SwampAnchor, &GlobalTransform)>,
        Query<(&crate::campfire::FireView, &GlobalTransform)>,
        Query<(&crate::wood::WoodView, &GlobalTransform)>,
        Res<crate::camera::CameraRig>,
        Query<(&crate::units::UnitView, &GlobalTransform)>,
        Res<AssetServer>,
        Res<crate::object_scale::ObjectScale>,
    ),
) {
    let Ok((entity, interaction, computed, mut node, mut vis)) = tooltip.single_mut() else {
        return;
    };
    let now = time.elapsed_secs();
    let nothing_selected = selection.units.is_empty() && !selection.is_changed();
    let forced = *state
        .forced
        .get_or_insert_with(|| std::env::var("QUERY").is_ok_and(|v| v == "1"));
    let asked = nothing_selected && (forced || mouse.just_pressed(MouseButton::Right));
    let target = match hovered.0.filter(|_| spell.0.is_none() && !off.0) {
        Some(crate::hover::HoverTarget::Unit(id)) => {
            Some(Target::Unit(id)).filter(|&t| asked || state.shown == Some(t))
        }
        Some(crate::hover::HoverTarget::Building(id)) => Some(Target::Building(id)),
        Some(crate::hover::HoverTarget::Tree(i)) => Some(Target::Tree(i)),
        Some(crate::hover::HoverTarget::Totem(id)) => Some(Target::Totem(id)),
        Some(crate::hover::HoverTarget::Vehicle(id)) => Some(Target::Vehicle(id)),
        Some(crate::hover::HoverTarget::Swamp(id)) => Some(Target::Swamp(id)),
        Some(crate::hover::HoverTarget::Campfire(id)) => Some(Target::Campfire(id)),
        Some(crate::hover::HoverTarget::Wood(i)) => Some(Target::Wood(i)),
        Some(crate::hover::HoverTarget::Ashes(cell)) => Some(Target::Ashes(cell)),
        Some(crate::hover::HoverTarget::Unexplored(cell)) => Some(Target::Unexplored(cell)),
        _ => None,
    }
    .filter(|&t| exists(&map.0, t));
    state.shown = state.shown.filter(|&t| exists(&map.0, t));
    if target != state.hovered_since.0 {
        state.hovered_since = (target, now, false);
    }
    let clicked = target.is_some()
        && nothing_selected
        && (forced || mouse.any_just_pressed([MouseButton::Right, MouseButton::Left]));
    state.hovered_since.2 |= clicked;
    // What a right click asked about a person stays while the button is held, wherever the cursor goes.
    let held = matches!(state.shown, Some(Target::Unit(_)))
        && mouse.pressed(MouseButton::Right)
        && !mouse.just_pressed(MouseButton::Right);
    let over = held || (state.shown.is_some() && *interaction != Interaction::None);
    let holding = over || (target.is_some() && target == state.shown);
    state.lost_at = if holding {
        None
    } else {
        state.lost_at.or(Some(now))
    };
    let rested = state.hovered_since.2 || now - state.hovered_since.1 >= crate::nature::HOVER_SECS;
    let lost_for = state.lost_at.map_or(0.0, |t| now - t);
    let before = state.shown;
    state.shown = crate::flyby::tooltip_now(&map.0, &sim_now)
        .or_else(|| sticky(state.shown, target, rested, over, lost_for));
    state.revealed =
        (state.revealed && state.shown == before) || (clicked && state.shown == target);
    let model = state
        .shown
        .and_then(|t| model_of(&map.0, t, &selection.units, state.revealed));
    let anchor = state.shown.and_then(|t| {
        let (cam, cam_t) = cams.single().ok()?;
        let top = match t {
            Target::Unit(id) => {
                let (_, gt) = people.iter().find(|(v, _)| v.0 == id)?;
                let scale = sizes.get(crate::object_scale::ObjectGroup::Units);
                gt.translation() + gt.up() * crate::units::health_bar::HEIGHT * scale
            }
            Target::Building(id) => {
                let b = map.0.building(id)?;
                let (_, gt) = views.iter().find(|(v, _)| v.0 == id)?;
                gt.translation() + gt.up() * heights.0.get(&b.id).copied().unwrap_or(1.0)
            }
            Target::Tree(i) => {
                let (_, gt, children) = trees.iter().find(|(v, _, _)| v.0 == i)?;
                let full = children
                    .iter()
                    .find_map(|c| tree_models.get(c).ok())?
                    .full_height;
                gt.translation() + Vec3::Y * size_factor(map.0.trees[i].visual_size()) * full
            }
            Target::Totem(id) => {
                let (view, gt) = totems.iter().find(|(v, _)| v.id == id)?;
                gt.translation() + gt.up() * view.top
            }
            Target::Vehicle(id) => {
                let (_, gt) = vehicles.iter().find(|(of, _)| of.id == id.raw())?;
                gt.translation()
                    + gt.up()
                        * crate::vehicles::top(&map.0, map.0.vehicle(id)?, curve.0.height_scale)
            }
            Target::Swamp(id) => {
                let (_, gt) = swamps.iter().find(|(a, _)| a.0 == id.raw())?;
                gt.translation() + gt.up() * crate::swamp::TOOLTIP_HEIGHT
            }
            Target::Campfire(id) => {
                let (_, gt) = fires.iter().find(|(v, _)| v.0 == id)?;
                gt.translation() + gt.up() * crate::campfire::TOOLTIP_HEIGHT
            }
            Target::Wood(i) => {
                let (_, gt) = woods.iter().find(|(v, _)| v.0 == i)?;
                gt.translation() + Vec3::Y * crate::wood::TOOLTIP_HEIGHT
            }
            Target::Ashes((x, z)) | Target::Unexplored((x, z)) => crate::grounded::ground_point(
                &map.0.terrain,
                rig.focus,
                &curve.0,
                Vec2::new(x as f32 + 0.5, z as f32 + 0.5),
            ),
        };
        cam.world_to_viewport(cam_t, top).ok()
    });
    let (Some(model), Some(at)) = (model, anchor) else {
        vis.set_if_neq(Visibility::Hidden);
        state.model = None;
        return;
    };
    let size = computed.size() * computed.inverse_scale_factor();
    // Clear of the health bar over a person's head.
    let above = match state.shown {
        Some(Target::Unit(_)) => ABOVE + OVER_HEALTH_BAR,
        _ => ABOVE,
    };
    (node.left, node.top) = (px(at.x - size.x / 2.0), px(at.y - size.y - above));
    vis.set_if_neq(Visibility::Inherited);
    if state.model.as_ref() == Some(&model) {
        return;
    }
    if shown_bars.0 != model.bars {
        shown_bars.0 = model.bars.clone();
    }
    if state.model.as_ref().is_some_and(|m| m.same_layout(&model)) {
        state.model = Some(model);
        return;
    }
    if state.model.as_ref().is_some_and(|m| m.same_shape(&model)) {
        update_content(
            &mut commands,
            &model,
            &mut icons,
            &mut images,
            &mut lines,
            &mut icon_slots,
            &mut arrows,
        );
        state.model = Some(model);
        return;
    }
    vis.set_if_neq(Visibility::Hidden);
    commands.entity(entity).despawn_children();
    commands.entity(entity).with_children(|t| {
        for (index, bar) in model
            .bars
            .iter()
            .enumerate()
            .filter(|(_, b)| b.kind.horizontal())
        {
            spawn_bar(t, index, *bar);
        }
        t.spawn((
            Node {
                flex_direction: FlexDirection::Row,
                column_gap: px(5),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|r| {
            for (index, bar) in model
                .bars
                .iter()
                .enumerate()
                .filter(|(_, b)| !b.kind.horizontal())
            {
                spawn_bar(r, index, *bar);
            }
            r.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(3),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|t| spawn_content(t, &model, &assets, &mut icons, &mut images));
        });
    });
    state.model = Some(model);
}

/// Width of a vertical bar, height of a horizontal one, in pixels.
const BAR_THICKNESS: f32 = 6.0;

/// How wide a life bar is at least, over a single order icon.
const LIFE_WIDTH: f32 = 48.0;

/// The shown tooltip's bar `index` (`ShownBars`).
#[derive(Component)]
struct TooltipBar(usize);

/// A bar (`progress_bar`): vertical (filling upwards, as tall as the tooltip's content) or horizontal (filling to
/// the right, as wide as the tooltip), its finer layer under the fill; kept up to date from `ShownBars` (`set_bars`).
fn spawn_bar(parent: &mut ChildSpawnerCommands, index: usize, bar: Bar) {
    let (shape, track) = match bar.kind.horizontal() {
        true => (
            crate::progress_bar::ProgressBar::horizontal(bar.kind.color(), bar.fine.is_some()),
            Node {
                height: px(BAR_THICKNESS),
                min_width: px(if bar.kind == BarKind::Life {
                    LIFE_WIDTH
                } else {
                    0.0
                }),
                ..default()
            },
        ),
        false => (
            crate::progress_bar::ProgressBar::vertical(bar.kind.color()),
            Node {
                width: px(BAR_THICKNESS),
                ..default()
            },
        ),
    };
    crate::progress_bar::spawn(parent, shape, track).insert(TooltipBar(index));
}

/// The shown tooltip's bars into their widgets.
fn set_bars(
    bars: Res<ShownBars>,
    mut widgets: Query<(&TooltipBar, &mut crate::progress_bar::ProgressBar)>,
) {
    for (index, mut widget) in &mut widgets {
        let Some(bar) = bars.0.get(index.0) else {
            continue;
        };
        let fill = bar.fill as f32 / game_core::vault::FULL as f32;
        if (widget.fill, widget.fine, widget.blocked) != (fill, bar.fine, bar.blocked) {
            (widget.fill, widget.fine, widget.blocked) = (fill, bar.fine, bar.blocked);
        }
    }
}

/// The tooltip's text lines and slot rows, each line/slot tagged (`TooltipLine`/`TooltipIcon`/`TooltipArrow`)
/// so `update_content` can redraw them in place later without despawning anything, as long as the shape
/// (`TooltipModel::same_shape`) stays the same.
/// The side of a building's picture before its name, pixels.
const PICTURE_SIZE: f32 = 20.0;

fn spawn_content(
    t: &mut ChildSpawnerCommands,
    model: &TooltipModel,
    assets: &AssetServer,
    icons: &mut IconImages,
    images: &mut Assets<Image>,
) {
    let picture = (model.picture)
        .filter(|_| !icons.original())
        .and_then(|kind| {
            crate::hud::build::generated_picture_asset(crate::blueprint::Plan::Building(kind))
        });
    for (k, line) in model.lines.iter().enumerate() {
        let text = (
            Text::new(line.clone()),
            TextFont {
                font_size: FontSize::Px(if k == 0 { 14.0 } else { 12.0 }),
                ..default()
            },
            TextColor(Color::WHITE),
            TextShadow::default(),
            Pickable::IGNORE,
            TooltipLine(k),
        );
        let picture = picture.as_ref().filter(|_| k == 0).map(|path| {
            (
                ImageNode::new(assets.load(path)),
                Node {
                    width: px(PICTURE_SIZE),
                    height: px(PICTURE_SIZE),
                    ..default()
                },
                Pickable::IGNORE,
            )
        });
        let name = |parent: &mut ChildSpawnerCommands| match picture {
            None => {
                parent.spawn(text);
            }
            Some(picture) => {
                parent
                    .spawn((
                        Node {
                            align_items: AlignItems::Center,
                            column_gap: px(5),
                            ..default()
                        },
                        Pickable::IGNORE,
                    ))
                    .with_children(|p| {
                        p.spawn(picture);
                        p.spawn(text);
                    });
            }
        };
        match model.toggle.filter(|_| k == 0) {
            Some(toggle) => {
                t.spawn((
                    Node {
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Start,
                        column_gap: px(8),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|top| {
                    name(top);
                    spawn_toggle(top, toggle, icons, images);
                });
            }
            None => name(t),
        }
    }
    for (row_index, row) in model.rows.iter().enumerate() {
        if row_index > 0 || !model.lines.is_empty() {
            t.spawn((
                Node {
                    height: px(1),
                    margin: UiRect::vertical(px(1)),
                    ..default()
                },
                BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.25)),
                Pickable::IGNORE,
            ));
        }
        let people = row
            .iter()
            .any(|s| matches!(s.icon, Icon::Unit { .. } | Icon::Placeholder(_)));
        let wood = row
            .iter()
            .any(|s| matches!(s.icon, Icon::Wood | Icon::NoWood));
        // The original's order sprites at their own size.
        let errands = icons.original() && row.iter().any(|s| matches!(s.icon, Icon::Errand(..)));
        let (w, h) = if wood {
            (WOOD_W, WOOD_H)
        } else {
            (SLOT_W, SLOT_H)
        };
        let mut start = 0;
        for len in line_lengths(row.len(), wood) {
            t.spawn((
                Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: px(1),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|line| {
                for (offset, slot) in row[start..start + len].iter().enumerate() {
                    let slot_index = start + offset;
                    line.spawn((
                        Node {
                            flex_direction: FlexDirection::Column,
                            ..default()
                        },
                        Pickable::IGNORE,
                    ))
                    .with_children(|cell| {
                        if people {
                            let arrow = (
                                Node {
                                    width: px(SLOT_W as f32),
                                    height: px(ARROW_H),
                                    ..default()
                                },
                                Pickable::IGNORE,
                                TooltipArrow(row_index, slot_index),
                            );
                            if slot.selected {
                                cell.spawn((selected_arrow_image(icons, images), arrow));
                            } else {
                                cell.spawn(arrow);
                            }
                        }
                        let mut icon = cell.spawn((
                            ImageNode::new(icons.get(slot.icon, images)),
                            Node {
                                width: if errands { auto() } else { px(w as f32) },
                                height: if errands { auto() } else { px(h as f32) },
                                ..default()
                            },
                            TooltipIcon(row_index, slot_index),
                        ));
                        if let Some(id) = slot.unit {
                            icon.insert((SlotUnit(id), Interaction::default()));
                        } else {
                            icon.insert(Pickable::IGNORE);
                        }
                    });
                }
            });
            start += len;
        }
    }
}

/// The arrow image over a selected slot's icon (`spawn_content`'s own literal, kept in one place).
fn selected_arrow_image(icons: &mut IconImages, images: &mut Assets<Image>) -> ImageNode {
    ImageNode::new(icons.get(Icon::Selected, images)).with_rect(Rect::new(
        0.0,
        12.0,
        ICON_W as f32,
        16.0,
    ))
}

/// Redraws an already-spawned tooltip whose shape (`TooltipModel::same_shape`) is unchanged from its last
/// model: sets each line's text, each icon's image/`SlotUnit`, and each arrow's presence, by its own
/// `(row, slot)`/line index - no despawn, so the box never blinks or needs to be hidden while it catches up.
#[allow(clippy::too_many_arguments)]
fn update_content(
    commands: &mut Commands,
    model: &TooltipModel,
    icons: &mut IconImages,
    images: &mut Assets<Image>,
    lines: &mut Query<(&TooltipLine, &mut Text)>,
    icon_slots: &mut Query<
        (Entity, &TooltipIcon, &mut ImageNode, Option<&SlotUnit>),
        Without<TooltipArrow>,
    >,
    arrows: &mut Query<(Entity, &TooltipArrow, Option<&ImageNode>)>,
) {
    for (line, mut text) in lines {
        if let Some(new) = model.lines.get(line.0).filter(|&new| *new != text.0) {
            text.0 = new.clone();
        }
    }
    for (entity, icon, mut image, unit) in icon_slots {
        let Some(slot) = model.rows.get(icon.0).and_then(|row| row.get(icon.1)) else {
            continue;
        };
        let handle = icons.get(slot.icon, images);
        if image.image != handle {
            image.image = handle;
        }
        if unit.map(|u| u.0) != slot.unit {
            match slot.unit {
                Some(id) => {
                    commands
                        .entity(entity)
                        .insert((SlotUnit(id), Interaction::default()))
                        .remove::<Pickable>();
                }
                None => {
                    commands
                        .entity(entity)
                        .remove::<(SlotUnit, Interaction)>()
                        .insert(Pickable::IGNORE);
                }
            }
        }
    }
    for (entity, arrow, image) in arrows {
        let selected = model
            .rows
            .get(arrow.0)
            .and_then(|row| row.get(arrow.1))
            .is_some_and(|s| s.selected);
        match (selected, image.is_some()) {
            (true, false) => {
                commands
                    .entity(entity)
                    .insert(selected_arrow_image(icons, images));
            }
            (false, true) => {
                commands.entity(entity).remove::<ImageNode>();
            }
            _ => {}
        }
    }
}

/// The tooltip's button, its sprites by state (normal, hovered, pressed) when the original files are there.
#[derive(Component)]
struct ToggleButton {
    toggle: Toggle,
    images: Option<[Handle<Image>; 3]>,
}

fn spawn_toggle(
    parent: &mut ChildSpawnerCommands,
    toggle: Toggle,
    icons: &mut IconImages,
    images: &mut Assets<Image>,
) {
    let (sprites, label) = toggle.look();
    let made: Option<Vec<(Handle<Image>, Vec2)>> =
        sprites.iter().map(|&i| icons.sprite(i, images)).collect();
    match made {
        Some(made) => {
            let size = made[0].1;
            let images = [made[0].0.clone(), made[1].0.clone(), made[2].0.clone()];
            let tint = if toggle.enabled() {
                Color::WHITE
            } else {
                DISABLED
            };
            parent.spawn((
                ImageNode::new(images[0].clone()).with_color(tint),
                Node {
                    width: px(size.x),
                    height: px(size.y),
                    ..default()
                },
                Interaction::default(),
                ToggleButton {
                    toggle,
                    images: Some(images),
                },
            ));
        }
        None => {
            parent
                .spawn((
                    Node {
                        padding: UiRect::axes(px(4), px(1)),
                        border: UiRect::all(px(1)),
                        ..default()
                    },
                    BackgroundColor(if toggle.enabled() {
                        BUTTON[0]
                    } else {
                        DISABLED
                    }),
                    BorderColor::all(Color::srgb(1.0, 0.84, 0.48)),
                    Interaction::default(),
                    ToggleButton {
                        toggle,
                        images: None,
                    },
                ))
                .with_child((
                    Text::new(label),
                    TextFont {
                        font_size: FontSize::Px(11.0),
                        ..default()
                    },
                    TextColor(Color::WHITE),
                    Pickable::IGNORE,
                ));
        }
    }
}

/// The text button's colours by state (normal, hovered, pressed), and a disabled button's tint.
const BUTTON: [Color; 3] = [
    Color::srgb(0.62, 0.42, 0.14),
    Color::srgb(0.75, 0.52, 0.18),
    Color::srgb(0.40, 0.25, 0.08),
];
const DISABLED: Color = Color::srgb(0.45, 0.45, 0.45);

/// The button shows its state; pressed, it sends its command. A disabled one stays greyed.
fn press_toggle(
    mut buttons: Query<
        (
            &Interaction,
            &ToggleButton,
            Option<&mut ImageNode>,
            Option<&mut BackgroundColor>,
        ),
        Changed<Interaction>,
    >,
    mut schedule: ResMut<crate::units::GameSchedule>,
    map: Res<CurrentMap>,
    mut selection: ResMut<Selection>,
    mut sounds: MessageWriter<crate::audio::PlaySound>,
) {
    for (interaction, button, image, bg) in &mut buttons {
        let Some(command) = button.toggle.command() else {
            continue;
        };
        let state = match interaction {
            Interaction::None => 0,
            Interaction::Hovered => 1,
            Interaction::Pressed => 2,
        };
        if let (Some(images), Some(mut image)) = (&button.images, image) {
            image.image = images[state].clone();
        }
        if let Some(mut bg) = bg {
            bg.0 = BUTTON[state];
        }
        if *interaction == Interaction::Pressed {
            if let Some(everyone) = unloaded(&map.0, button.toggle) {
                selection.units = everyone;
            }
            sounds.write(crate::audio::PlaySound::flat(crate::audio::SoundCue::Click));
            schedule.issue(command);
        }
    }
}

/// Who the unload button gets off, to select: everyone aboard its vehicle (a click on the ground next to it gets only
/// those selected off). None for another button.
pub fn unloaded(map: &GameMap, toggle: Toggle) -> Option<Vec<UnitId>> {
    let Toggle::Unload { vehicle, .. } = toggle else {
        return None;
    };
    map.vehicle(vehicle).map(|v| v.passengers.clone())
}

/// A click on a person's slot adds that unit to the selection; with Shift, everyone in the tooltip's slots.
fn select_from_slot(
    slots: Query<(&Interaction, &SlotUnit), Changed<Interaction>>,
    every_slot: Query<&SlotUnit>,
    keys: crate::keymap::Shortcuts,
    mut selection: ResMut<Selection>,
) {
    for (interaction, slot) in &slots {
        if *interaction == Interaction::Pressed {
            for id in slot_pick(slot.0, every_slot.iter().map(|s| s.0), keys.mods().shift) {
                selection.add(id);
            }
        }
    }
}

/// Who a click on `clicked`'s slot selects: that unit, or with `all` (Shift) everyone in `slots`.
fn slot_pick(clicked: UnitId, slots: impl Iterator<Item = UnitId>, all: bool) -> Vec<UnitId> {
    if all { slots.collect() } else { vec![clicked] }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::building::Stage;
    use game_core::tribes::TribeId;

    fn icons(row: &[Slot]) -> Vec<Icon> {
        row.iter().map(|s| s.icon).collect()
    }

    #[test]
    fn a_slot_click_picks_its_unit_or_with_shift_everyone() {
        let ids = [3, 5, 8].map(UnitId::from_raw);
        assert_eq!(slot_pick(ids[1], ids.into_iter(), false), [ids[1]]);
        assert_eq!(slot_pick(ids[1], ids.into_iter(), true), ids);
    }

    #[test]
    fn a_right_click_tells_the_life_and_orders_of_the_player_s_own_only() {
        let mut map = GameMap::sandbox_units();
        let own = map.units.iter().position(|u| u.owner == TribeId::Blue);
        let own = own.unwrap();
        let id = map.units[own].id;
        let model = unit_model(&map, id).unwrap();
        assert_eq!(model.lines, Vec::<String>::new());
        assert_eq!(model.bars[0].fill, game_core::vault::FULL);
        assert_eq!(icons(&model.rows[0]), [Icon::Errand(None, false)]);
        let max = map.units[own].health.max();
        map.units[own].health.damage(max / 2);
        let to = (map.units[own].x.wrapping_add(4096), map.units[own].z);
        map.apply(&game_core::command::Command::OrderUnit {
            player: TribeId::Blue,
            unit: id,
            order: game_core::unit::Order::MoveTo { x: to.0, z: to.1 },
        });
        let model = unit_model(&map, id).unwrap();
        assert!(model.bars[0].fill.abs_diff(game_core::vault::FULL / 2) <= 1);
        let moving = Icon::Errand(Some(Errand::Move), false);
        assert_eq!(icons(&model.rows[0]), [moving]);
        for other in map.units.iter().filter(|u| u.owner != TribeId::Blue) {
            assert_eq!(unit_model(&map, other.id), None);
        }
    }

    #[test]
    fn every_order_has_its_own_icon_of_ours_and_of_the_original() {
        let board = Errand::Board(game_core::id::Id::from_raw(1));
        let all = [
            Errand::Move,
            Errand::Attack,
            Errand::Enter,
            Errand::Gather,
            Errand::Arson,
            Errand::Work,
            board,
            Errand::Pray,
            Errand::Disguise,
            Errand::Guard,
        ];
        let all: Vec<_> = all.into_iter().map(Some).chain([None]).collect();
        for (k, &a) in all.iter().enumerate() {
            assert!(errand_shape(a).iter().all(|l| l.len() <= ICON_W), "{a:?}");
            for &b in &all[..k] {
                assert_ne!(errand_pixels(a), errand_pixels(b), "{a:?} {b:?}");
                assert_ne!(errand_sprite(a, false), errand_sprite(b, false));
            }
        }
    }

    #[test]
    fn a_removed_thing_no_longer_exists() {
        let mut map = GameMap::sandbox_buildings();
        let last = map.buildings.last().unwrap().id;
        assert!(exists(&map, Target::Building(last)));
        map.buildings.pop();
        assert!(!exists(&map, Target::Building(last)));
        assert!(!exists(&map, Target::Tree(map.trees.len())));
        let gone = map.add_totem(game_core::totem::Totem::new(
            game_core::totem::TotemKind::StoneHead,
            (100, 100),
        ));
        assert!(exists(&map, Target::Totem(gone)));
        map.totems.pop();
        assert!(!exists(&map, Target::Totem(gone)));
    }

    #[test]
    fn rows_wrap_at_ten_and_sixteen_at_eight_wood_at_four() {
        assert_eq!(line_lengths(6, false), vec![6]);
        assert_eq!(line_lengths(10, false), vec![10]);
        assert_eq!(line_lengths(12, false), vec![10, 2]);
        assert_eq!(line_lengths(16, false), vec![8, 8]);
        assert_eq!(line_lengths(20, false), vec![10, 10]);
        assert!(line_lengths(0, false).is_empty());
        assert_eq!(
            line_lengths(5, true),
            vec![4, 1],
            "as the original's 5 wood"
        );
        assert_eq!(line_lengths(11, true), vec![4, 4, 3]);
    }

    #[test]
    fn a_site_shows_its_braves_and_wood_as_slots() {
        let mut map = GameMap::sandbox_buildings();
        let site = map
            .place_building(
                crate::units::PLAYER,
                BuildingKind::Hut { size: 1 },
                (88 * 512, 64 * 512),
                0,
            )
            .and_then(|id| map.building_index(id))
            .unwrap();
        let brave = map
            .units
            .iter()
            .find(|u| u.kind == UnitKind::Brave)
            .unwrap()
            .id;
        map.apply(&game_core::command::Command::OrderUnit {
            player: TribeId::Blue,
            unit: brave,
            order: game_core::unit::Order::Build {
                site: (88 * 512, 64 * 512),
            },
        });
        (map.buildings[site].stock, map.buildings[site].used) = (1, 1);
        let model = building_model(&map, site, &[], false);
        assert_eq!(model.lines, vec!["Hut 1".to_string()]);
        let people = &model.rows[0];
        assert_eq!(people.len(), 6, "max braves");
        assert_eq!(
            people[0],
            Slot {
                icon: Icon::Unit {
                    kind: UnitKind::Brave,
                    tribe: Owner::Tribe(TribeId::Blue)
                },
                unit: Some(brave),
                selected: false
            },
            "a click selects him"
        );
        assert!(
            building_model(&map, site, &[brave], false).rows[0][0].selected,
            "marked once selected"
        );
        assert_eq!(
            people[1],
            Slot {
                icon: Icon::Placeholder(UnitKind::Brave),
                unit: None,
                selected: false
            }
        );
        assert_eq!(
            icons(&model.rows[1]),
            vec![Icon::Wood, Icon::Wood, Icon::NoWood],
            "2 of 3 provided, nothing to select"
        );
        assert!(model.rows[1].iter().all(|s| s.unit.is_none()));
    }

    #[test]
    fn a_full_hut_and_others_buildings() {
        let map = GameMap::sandbox_buildings();
        let busy = map
            .buildings
            .iter()
            .position(|b| {
                b.owner == TribeId::Blue
                    && b.kind == BuildingKind::Hut { size: 1 }
                    && b.stage() == Stage::Built
                    && b.inside > 0
            })
            .unwrap();
        let model = building_model(&map, busy, &[], false);
        assert!(
            model.rows[0]
                .iter()
                .all(|s| matches!(s.icon, Icon::Unit { .. }) && s.unit.is_some()),
            "3 inside out of 3"
        );
        assert_eq!(icons(&model.rows[1]), vec![Icon::Wood; 3], "the wood in it");
        let red = map
            .buildings
            .iter()
            .position(|b| b.owner == TribeId::Red)
            .unwrap();
        assert!(
            building_model(&map, red, &[], false).rows.is_empty(),
            "not theirs: the name only"
        );
    }

    #[test]
    fn a_clicked_tower_of_another_tribe_shows_who_is_in_not_selectable() {
        let mut map = GameMap::sandbox_buildings();
        let hut = map
            .buildings
            .iter()
            .position(|b| {
                b.owner == TribeId::Red
                    && b.kind != BuildingKind::DrumTower
                    && b.stage() == Stage::Built
                    && game_core::occupancy::room(b.kind) > 0
            })
            .unwrap();
        assert!(
            building_model(&map, hut, &[], true).rows.is_empty(),
            "only a tower shows who is in"
        );
        let red = map
            .buildings
            .iter()
            .position(|b| b.kind == BuildingKind::DrumTower && b.stage() == Stage::Built)
            .unwrap();
        map.buildings[red].owner = Owner::Tribe(TribeId::Red);
        let id = map.buildings[red].id;
        let model = building_model(&map, red, &[], true);
        assert_eq!(model.lines, vec![map.buildings[red].kind.name()]);
        assert!(
            model.rows[0]
                .iter()
                .all(|s| s.icon == Icon::Placeholder(UnitKind::Brave)),
            "empty: its places"
        );
        let unit = map
            .units
            .iter()
            .position(|u| u.kind == UnitKind::Brave && u.is_alive())
            .unwrap();
        (map.units[unit].owner, map.units[unit].action) =
            (Owner::Tribe(TribeId::Red), game_core::unit::Action::Idle);
        map.units[unit].inside = Some(game_core::unit::Inside {
            building: id,
            door: map.buildings[red].door(),
        });
        let row = &building_model(&map, red, &[map.units[unit].id], true).rows[0];
        assert!(
            matches!(
                row[0].icon,
                Icon::Unit {
                    tribe: Owner::Tribe(TribeId::Red),
                    ..
                }
            ),
            "the unit inside"
        );
        assert!(
            row.iter().all(|s| s.unit.is_none() && !s.selected),
            "not ours to select"
        );
        assert_eq!(building_model(&map, red, &[], true).toggle, None);
    }

    #[test]
    fn the_players_flat_buildings_have_the_dismantle_toggle() {
        let mut map = GameMap::sandbox_buildings();
        let hut = map
            .buildings
            .iter()
            .position(|b| {
                b.owner == TribeId::Blue
                    && b.kind == BuildingKind::Hut { size: 1 }
                    && b.stage() == Stage::Built
            })
            .unwrap();
        let building = map.buildings[hut].id;
        let toggle = building_model(&map, hut, &[], false)
            .toggle
            .expect("built: dismantle");
        assert_eq!(
            toggle,
            Toggle::Dismantle {
                building,
                on: false
            }
        );
        assert_eq!(toggle.look(), (DISMANTLE_BUTTON, "Dismantle"));
        map.apply(&toggle.command().unwrap());
        let toggle = building_model(&map, hut, &[], false).toggle.unwrap();
        assert_eq!(
            (toggle, toggle.look()),
            (
                Toggle::Dismantle { building, on: true },
                (REBUILD_BUTTON, "Rebuild")
            )
        );
        let plan = map
            .buildings
            .iter()
            .position(|b| b.owner == TribeId::Blue && b.stage() == Stage::Blueprint)
            .unwrap();
        assert_eq!(
            building_model(&map, plan, &[], false).toggle,
            None,
            "a plan is cancelled instead"
        );
        let red = map
            .buildings
            .iter()
            .position(|b| b.owner == TribeId::Red)
            .unwrap();
        assert_eq!(building_model(&map, red, &[], false).toggle, None);
    }

    #[test]
    fn a_vehicle_hut_shows_its_crew_the_vehicles_wood_and_its_work() {
        let mut map = GameMap::sandbox_buildings();
        let hut = map
            .buildings
            .iter()
            .position(|b| {
                b.owner == TribeId::Blue
                    && b.kind == BuildingKind::BoatHut
                    && b.stage() == Stage::Built
            })
            .unwrap();
        map.buildings[hut].stock = 2;
        let model = building_model(&map, hut, &[], false);
        assert_eq!(
            model.rows[0].len(),
            game_core::vehicle::VehicleKind::Boat.crew() as usize
        );
        assert_eq!(
            icons(&model.rows[1]),
            vec![Icon::Wood, Icon::Wood, Icon::NoWood, Icon::NoWood],
            "2 of a boat's 4"
        );
        assert_eq!(
            (model.bars[0].kind, model.bars[0].fill),
            (BarKind::Training, game_core::vault::FULL / 2),
            "half of it there"
        );
    }

    #[test]
    fn a_piece_of_wood_on_the_ground_shows_its_name_only() {
        let mut map = GameMap::sandbox_walk();
        map.wood = vec![game_core::wood::WoodPiece::new(100, 100)];
        let model = model_of(&map, Target::Wood(0), &[], false).unwrap();
        assert_eq!(model.lines, vec!["Wood".to_string()]);
        assert!(model.rows.is_empty() && model.bars.is_empty() && model.toggle.is_none());
        assert!(exists(&map, Target::Wood(0)) && !exists(&map, Target::Wood(1)));
    }

    #[test]
    fn a_camp_fire_shows_its_guards_and_only_to_its_tribe() {
        use game_core::campfire::Campfire;
        let mut map = GameMap::sandbox_buildings();
        map.campfires.clear();
        let fire = map
            .place_campfire(game_core::tribes::TribeId::Blue, (84, 70))
            .unwrap();
        let braves: Vec<UnitId> = map
            .units
            .iter()
            .filter(|u| u.kind == UnitKind::Brave && u.owner == crate::units::PLAYER)
            .take(2)
            .map(|u| u.id)
            .collect();
        for c in map.gather(crate::units::PLAYER, &braves, fire) {
            map.apply(&c);
        }
        let model = campfire_model(&map, fire, &braves[..1]).unwrap();
        assert_eq!(model.lines, vec!["Camp fire".to_string()]);
        assert_eq!(model.rows.len(), 1);
        let ids: Vec<Option<UnitId>> = model.rows[0].iter().map(|s| s.unit).collect();
        assert_eq!(ids, braves.iter().map(|&b| Some(b)).collect::<Vec<_>>());
        assert!(model.rows[0][0].selected && !model.rows[0][1].selected);
        map.campfires
            .push(Campfire::new(99, game_core::tribes::TribeId::Red, (90, 70)));
        assert_eq!(campfire_model(&map, 99, &[]), None, "another tribe's");
        assert!(exists(&map, Target::Campfire(99)) && !exists(&map, Target::Campfire(7)));
    }

    #[test]
    fn a_vehicle_shows_its_seats_and_unloads_only_by_the_shore() {
        use game_core::vehicle::{Vehicle, VehicleKind};
        let mut map = GameMap::sandbox_buildings();
        let shore = (64 * 512 + 256, 112 * 512 + 256);
        let boat = map.add_vehicle(Vehicle::new(
            VehicleKind::Boat,
            TribeId::Blue,
            shore,
            game_core::angle::Angle::ZERO,
        ));
        assert_eq!(
            vehicle_model(&map, boat, &[]).unwrap().toggle,
            None,
            "empty: nothing to unload"
        );
        let brave = map
            .units
            .iter()
            .find(|u| u.kind == UnitKind::Brave && u.inside.is_none())
            .unwrap()
            .id;
        map.unit_mut(brave).unwrap().aboard = Some(boat);
        map.vehicles
            .get_mut(boat)
            .unwrap()
            .seat(brave, TribeId::Blue);
        let model = vehicle_model(&map, boat, &[]).unwrap();
        assert_eq!(model.lines, vec!["Boat".to_string()]);
        assert_eq!(
            icons(&model.rows[0]),
            [
                vec![Icon::Unit {
                    kind: UnitKind::Brave,
                    tribe: Owner::Tribe(TribeId::Blue)
                }],
                vec![Icon::Placeholder(UnitKind::Brave); 4]
            ]
            .concat()
        );
        let toggle = model.toggle.unwrap();
        assert_eq!(
            (toggle, toggle.look().1),
            (
                Toggle::Unload {
                    vehicle: boat,
                    can: true
                },
                "Unload"
            )
        );
        assert_eq!(
            toggle.command(),
            Some(game_core::command::Command::Unload {
                player: TribeId::Blue,
                vehicle: boat
            })
        );
        map.vehicles.get_mut(boat).unwrap().x += 10 * 512;
        map.vehicles.get_mut(boat).unwrap().z += 8 * 512;
        let toggle = vehicle_model(&map, boat, &[]).unwrap().toggle.unwrap();
        assert!(!toggle.enabled(), "out at sea");
        assert_eq!(
            unloaded(&map, toggle),
            Some(vec![brave]),
            "the button selects everyone aboard"
        );
        let red = Vehicle::new(
            VehicleKind::Boat,
            TribeId::Red,
            (0, 0),
            game_core::angle::Angle::default(),
        );
        *map.vehicles.get_mut(boat).unwrap() = red;
        assert!(
            vehicle_model(&map, boat, &[]).unwrap().rows.is_empty(),
            "not ours: the name only"
        );
    }

    #[test]
    fn a_pyramid_names_its_reward_until_granted_and_has_a_shaman_place() {
        let mut map = GameMap::sandbox_worship();
        let v = map
            .buildings
            .iter()
            .position(|b| b.kind == BuildingKind::Vault)
            .unwrap();
        let model = building_model(&map, v, &[], false);
        assert_eq!(model.lines[1], "Teaches: Temple");
        assert_eq!(
            model.rows,
            vec![vec![Slot {
                icon: Icon::Placeholder(UnitKind::Shaman),
                unit: None,
                selected: false
            }]]
        );
        assert_eq!(
            model.bars,
            vec![Bar {
                kind: BarKind::Prayer,
                fill: 0,
                blocked: false,
                fine: None
            }],
            "prayer bar, empty"
        );
        map.buildings[v].vault.as_mut().unwrap().phase =
            game_core::vault::VaultPhase::Praying { progress: 60 };
        assert_eq!(
            building_model(&map, v, &[], false).bars[0].fill,
            600,
            "60 of 100"
        );
        map.buildings[v].vault.as_mut().unwrap().grant();
        let spent = building_model(&map, v, &[], false);
        assert_eq!(
            (spent.lines.len(), spent.rows.len(), spent.bars.len()),
            (1, 0, 0),
            "granted: its name only"
        );
    }

    #[test]
    fn the_tooltip_stays_while_its_building_or_itself_has_the_cursor() {
        assert_eq!(
            sticky(None, Some(3), false, false, 0.0),
            None,
            "not rested yet"
        );
        assert_eq!(
            sticky(None, Some(3), true, false, 0.0),
            Some(3),
            "rested: shown"
        );
        assert_eq!(
            sticky(Some(3), Some(3), false, false, 0.0),
            Some(3),
            "still on it"
        );
        assert_eq!(
            sticky(Some(3), None, false, true, 5.0),
            Some(3),
            "on the tooltip"
        );
        assert_eq!(
            sticky(Some(3), None, false, false, GRACE_SECS / 2.0),
            Some(3),
            "crossing the gap"
        );
        assert_eq!(
            sticky(Some(3), None, false, false, GRACE_SECS),
            None,
            "focus lost"
        );
        assert_eq!(
            sticky(Some(3), Some(5), false, false, 0.0),
            None,
            "another building, not rested yet"
        );
        assert_eq!(sticky(Some(3), Some(5), true, false, 0.0), Some(5));
    }

    #[test]
    fn a_tree_shows_its_current_wood_only() {
        let mut map = GameMap::sandbox_buildings();
        map.trees[0].size = 3;
        let model = tree_model(&map, 0).unwrap();
        assert_eq!(model.lines, vec!["Tree".to_string()]);
        assert_eq!(
            icons(&model.rows[0]),
            vec![Icon::Wood; 3],
            "no placeholders: its capacity is not known"
        );
        map.trees[0].size = 0;
        assert_eq!(tree_model(&map, 0), None, "no wood: no tooltip");
    }

    #[test]
    fn a_totem_shows_its_places_for_prayers_never_its_reward() {
        let map = GameMap::sandbox_worship();
        let eight = map.totems.iter().find(|t| t.prayers == 8).unwrap().id;
        let model = totem_model(&map, eight, &[]).unwrap();
        assert_eq!(model.lines.len(), 1, "its name only");
        assert_eq!(
            icons(&model.rows[0]),
            vec![Icon::Placeholder(UnitKind::Brave); 8]
        );
        let shaman = map.totems.iter().find(|t| t.shaman_only).unwrap().id;
        assert_eq!(
            icons(&totem_model(&map, shaman, &[]).unwrap().rows[0]),
            vec![Icon::Placeholder(UnitKind::Shaman)]
        );
    }

    #[test]
    fn a_bar_moving_keeps_the_tooltip_drawn() {
        let bar = |fill, blocked| Bar {
            kind: BarKind::Training,
            fill,
            blocked,
            fine: Some((fill as u32, 1000)),
        };
        let model = |bars| TooltipModel {
            lines: vec!["Warrior hut".into()],
            bars,
            ..default()
        };
        assert!(
            model(vec![bar(100, false)]).same_layout(&model(vec![bar(400, true)])),
            "fills and blinking only"
        );
        assert!(
            !model(vec![bar(100, false)]).same_layout(&model(vec![])),
            "a bar gone"
        );
        assert!(
            !model(vec![]).same_layout(&TooltipModel {
                lines: vec!["Hut 1".into()],
                ..default()
            }),
            "another text"
        );
    }

    #[test]
    fn a_training_unit_making_someone_has_the_double_bar() {
        let mut map = GameMap::sandbox_buildings();
        let id = map.add_building(game_core::building::Building::new(
            BuildingKind::WarriorTraining,
            crate::units::PLAYER,
            40 * 512,
            90 * 512,
            0,
        ));
        let i = map.building_index(id).unwrap();
        assert!(
            building_model(&map, i, &[], false).bars.is_empty(),
            "making nothing: no bar"
        );
        map.buildings[i].production = Some(game_core::production::Production {
            stored: 875,
            cost: 3500,
            short: true,
        });
        let bars = building_model(&map, i, &[], false).bars;
        assert_eq!(
            bars,
            vec![Bar {
                kind: BarKind::Training,
                fill: 250,
                blocked: true,
                fine: Some((875, 3500))
            }]
        );
    }

    #[test]
    fn a_built_hut_shows_its_breed_and_grow_bars() {
        let mut map = GameMap::sandbox_buildings();
        let id = map.add_building(game_core::building::Building::new(
            BuildingKind::Hut { size: 1 },
            crate::units::PLAYER,
            40 * 512,
            90 * 512,
            0,
        ));
        let i = map.building_index(id).unwrap();
        map.buildings[i].breed = 10;
        map.buildings[i].grow = 100;
        let breed_target = map.hut_breed_target(&map.buildings[i]).unwrap() as u32;
        let grow_target = map.hut_grow_target(&map.buildings[i]).unwrap() as u32;
        let bars = building_model(&map, i, &[], false).bars;
        assert_eq!(
            bars[0],
            Bar {
                kind: BarKind::Birth,
                fill: (10 * game_core::vault::FULL as u32 / breed_target) as u16,
                blocked: false,
                fine: None
            }
        );
        assert_eq!(
            bars[1],
            Bar {
                kind: BarKind::Growth,
                fill: (100 * game_core::vault::FULL as u32 / grow_target) as u16,
                blocked: false,
                fine: None
            }
        );
    }

    #[test]
    fn bars_stand_vertical_on_the_left_but_training_across_the_top() {
        assert!(BarKind::Training.horizontal());
        assert!(
            ![BarKind::Prayer, BarKind::Growth, BarKind::Birth]
                .iter()
                .any(|k| k.horizontal())
        );
        assert_ne!(
            BarKind::Growth.color(),
            BarKind::Birth.color(),
            "a house's two bars apart"
        );
        assert_ne!(
            BarKind::Training.color(),
            crate::progress_bar::FINE,
            "the training bar's two fills apart"
        );
        let map = GameMap::sandbox_worship();
        assert_eq!(
            totem_model(&map, map.totems[0].id, &[]).unwrap().bars[0].kind,
            BarKind::Prayer
        );
        assert!(
            tree_model(&map, 0).is_none_or(|m| m.bars.is_empty()),
            "a tree has no bar"
        );
    }

    #[test]
    fn land_not_explored_yet_says_so_until_it_is() {
        let mut map = GameMap::sandbox_walk();
        let there = Target::Unexplored((90, 90));
        assert!(!exists(&map, there), "no fog on this map");
        map.enable_fog();
        assert!(exists(&map, there));
        let model = model_of(&map, there, &[], false).unwrap();
        assert_eq!(model.lines, ["Not explored yet"]);
        map.fog.as_mut().unwrap().reveal_all((90, 90), 2);
        assert!(!exists(&map, there));
    }

    #[test]
    fn icons_are_drawn_filled_or_greyed() {
        let pixels = |icon| icon_pixels(icon).chunks(4).filter(|p| p[3] > 0).count();
        let brave = Icon::Unit {
            kind: UnitKind::Brave,
            tribe: Owner::Tribe(TribeId::Blue),
        };
        assert!(pixels(brave) > 30);
        assert_eq!(
            pixels(brave),
            pixels(Icon::Placeholder(UnitKind::Brave)),
            "same shape"
        );
        assert!(
            pixels(Icon::Unit {
                kind: UnitKind::Shaman,
                tribe: Owner::Tribe(TribeId::Blue)
            }) > pixels(brave),
            "with her staff"
        );
        assert_ne!(
            icon_pixels(brave),
            icon_pixels(Icon::Unit {
                kind: UnitKind::Brave,
                tribe: Owner::Tribe(TribeId::Red)
            }),
            "tribe colour"
        );
        assert_eq!(icon_pixels(Icon::Wood).len(), WOOD_W * WOOD_H * 4);
        assert_eq!(pixels(Icon::Wood), pixels(Icon::NoWood), "same shape");
        assert!(
            pixels(Icon::Selected) > 0
                && icon_pixels(Icon::Selected)[..12 * ICON_W * 4]
                    .iter()
                    .all(|&b| b == 0),
            "the arrow in the bottom rows"
        );
    }

    #[test]
    fn a_figure_stands_at_the_bottom_centre_greyed_when_empty() {
        let sprite = Sprite {
            width: 2,
            height: 1,
            pixels: vec![Some(1), None],
        };
        let palette = [[0, 0, 0], [0, 200, 180]];
        let at = |px: &[u8], x: usize, y: usize| px[(y * SLOT_W + x) * 4..][..4].to_vec();
        let filled = sprite_pixels(&sprite, &palette, false, (SLOT_W, SLOT_H));
        assert_eq!(filled.len(), SLOT_W * SLOT_H * 4);
        assert_eq!(at(&filled, 8, SLOT_H - 1), vec![0, 200, 180, 255]);
        assert_eq!(filled.chunks(4).filter(|p| p[3] > 0).count(), 1);
        let greyed = sprite_pixels(&sprite, &palette, true, (SLOT_W, SLOT_H));
        assert_eq!(at(&greyed, 8, SLOT_H - 1), vec![138, 138, 138, 150]);
    }

    #[test]
    fn every_kind_but_wildmen_has_its_own_figure() {
        let figures: Vec<_> = UnitKind::ALL
            .iter()
            .filter_map(|&k| figure_sprite(k))
            .collect();
        assert_eq!(figures.len(), UNIT_FIGURES.count());
        assert!(figures.iter().all(|f| UNIT_FIGURES.contains(f)));
        assert_eq!(figure_sprite(UnitKind::Wildman), None);
        assert_eq!(figure_sprite(UnitKind::Brave), Some(*UNIT_FIGURES.start()));
    }
}
