//! Unit selection, as in the original: left click on one of your units selects it (Ctrl adds or
//! removes it), left drag draws a box that selects your units inside it (Ctrl adds them), right
//! click clears the selection. The shaman is a unit like the others here; clicking her panel preview
//! selects her alone (`select_only`). Left click on the ground sends
//! the selection there, each unit to a free cell of its own (`GameMap::dispatch`), or round one of
//! the player's camp fires when clicked on it (`ground_click`); on a tree, braves cut it and the others
//! walk next to it (`GameMap::cut_orders`); on a wood pile, braves with empty hands pick up a piece
//! each (`GameMap::pick_orders`); on one of the player's buildings still to build, braves work on it
//! (`GameMap::build_orders`); Shift + right click on one of the player's camp fires puts it out, on
//! a plan not flat yet cancels it, and keeps the selection (`shift_right_click`); X stops.
//! With Ctrl held, these orders are chained after the units' current ones (`chained`). Only selected units show their health bar, and the
//! cursor shows how many units are selected when more than one. While a spell is aimed the mouse
//! belongs to it (`hud::spells`): clicks neither select nor send units.

use super::{PLAYER, UnitView, world_units};
use crate::camera::{CameraRig, CurveParamsRes};
use crate::grounded::pick_ground;
use crate::hud::PanelArea;
use crate::ui_button::Interaction;
use crate::world::CurrentMap;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use game_core::command::Command;
use game_core::unit::{Order, PickableUnit, Target, Unit, UnitId};

/// Cursor travel (screen pixels) before a press becomes a box drag.
pub const DRAG_PX: f32 = 6.0;
/// A click hits a unit within this many pixels of its feet-to-head line.
pub const HIT_PX: f32 = 10.0;
/// Below this diagonal (pixels) a box that catches nobody was a click that wobbled (the cursor follows raw mouse
/// motion, sped up; quick clicks were seen drifting up to 44 px): ours.
pub const CLICK_SLOP_PX: f32 = 64.0;
/// Height of a unit's hit line, in cells (the shaman sprite is ~0.39 cell tall).
pub const UNIT_HEIGHT: f32 = 0.4;
const BOX_BORDER: Color = Color::srgba(1.0, 1.0, 0.95, 0.85);
const BOX_FILL: Color = Color::srgba(1.0, 1.0, 0.95, 0.08);

/// The local player's selected units, by `Unit::id`, in selection order.
#[derive(Resource, Default, Debug, Clone, PartialEq)]
pub struct Selection {
    pub units: Vec<UnitId>,
}

/// Which selection the in-progress patrol build covers (units.md "Patrol orders"), so a second
/// Ctrl+Alt+click on the same, unchanged selection appends a point instead of starting a fresh
/// sequence. Cleared to `None` wherever `Selection` is deliberately reassigned by the player (a click,
/// a box, a deselect, boarding crew), not just when its content differs from this: reselecting an
/// identical group later still starts fresh rather than silently resuming an old one. Purely a
/// client-side UI decision (which `Command` to send next), not simulation state, like `Mods`.
#[derive(Resource, Default)]
pub struct PatrolSession(Option<Vec<UnitId>>);

/// A unit the player could pick (hover, select), as seen on screen. Only made from a `PickableUnit`:
/// a flung or lifted unit is never on screen to pick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OnScreen {
    id: UnitId,
    feet: Vec2,
    head: Vec2,
    /// From the camera: the frontmost is drawn last.
    depth: f32,
}

impl OnScreen {
    pub fn unit(&self) -> UnitId {
        self.id
    }

    pub fn head(&self) -> Vec2 {
        self.head
    }

    pub fn new(unit: PickableUnit, feet: Vec2, head: Vec2) -> Self {
        OnScreen {
            id: unit.id,
            feet,
            head,
            depth: 0.0,
        }
    }

    pub fn at_depth(self, depth: f32) -> Self {
        OnScreen { depth, ..self }
    }

    /// Its drawn sprite's rectangle: from its feet to its head, `SPRITE_ASPECT` of that wide.
    pub fn sprite_rect(&self) -> Rect {
        let tall = self.feet.distance(self.head);
        let mid = (self.feet + self.head) / 2.0;
        let half = Vec2::new(tall * SPRITE_ASPECT / 2.0, tall / 2.0);
        Rect::from_corners(mid - half, mid + half)
    }

    pub fn id(&self) -> UnitId {
        self.id
    }
}

impl Selection {
    pub fn contains(&self, id: UnitId) -> bool {
        self.units.contains(&id)
    }

    pub fn clear(&mut self) {
        self.units.clear();
    }

    pub fn select_only(&mut self, id: UnitId) {
        self.units = vec![id];
    }

    /// Adds `id` to the selection (a tooltip slot's click); already selected, it stays.
    pub fn add(&mut self, id: UnitId) {
        if !self.contains(id) {
            self.units.push(id);
        }
    }

    /// Click on a unit. `add` (Ctrl) toggles it in the selection instead of replacing it.
    pub fn click(&mut self, id: UnitId, add: bool) {
        if !add {
            self.select_only(id);
        } else if let Some(i) = self.units.iter().position(|&u| u == id) {
            self.units.remove(i);
        } else {
            self.units.push(id);
        }
    }

    /// Box over `hits`; `add` (Ctrl) keeps the current selection. An empty box changes nothing (right click
    /// deselects).
    pub fn select_box(&mut self, hits: &[OnScreen], add: bool) {
        if hits.is_empty() {
            return;
        }
        if !add {
            self.clear();
        }
        for h in hits {
            if !self.contains(h.id) {
                self.units.push(h.id);
            }
        }
    }

    /// Drops units that can no longer be selected (dead, gone, flung, inside something).
    pub fn retain(&mut self, units: &[Unit]) {
        self.units
            .retain(|&id| units.iter().any(|u| u.id == id && selectable(u).is_some()));
    }

    /// One order per selected unit.
    pub fn commands(&self, order: Order) -> Vec<Command> {
        self.units
            .iter()
            .map(|&unit| Command::OrderUnit {
                player: PLAYER,
                unit,
                order,
            })
            .collect()
    }
}

/// The player's own living units, unless locked (`Unit::pickable`). People aboard a vehicle stay selectable:
/// a move order to them moves their vehicle.
pub fn selectable(u: &Unit) -> Option<PickableUnit<'_>> {
    (u.owner == PLAYER && u.is_alive() && !u.locked())
        .then(|| u.pickable())
        .flatten()
}

/// A person's sprite, as wide as this much of its height [guess: our sprites' own proportion].
pub const SPRITE_ASPECT: f32 = 0.5;

/// The person hovered: the frontmost whose sprite rectangle holds the cursor (rev/spells.md "When a click is on a
/// person" [exe]: the last drawn).
pub fn unit_in_sprite(cursor: Vec2, units: &[OnScreen]) -> Option<OnScreen> {
    units
        .iter()
        .filter(|u| u.sprite_rect().contains(cursor))
        .min_by(|a, b| a.depth.total_cmp(&b.depth))
        .copied()
}

/// The unit under the cursor: nearest feet-to-head line within `HIT_PX`.
pub fn unit_at(cursor: Vec2, units: &[OnScreen]) -> Option<OnScreen> {
    units
        .iter()
        .map(|u| (segment_distance(cursor, u.feet, u.head), u))
        .filter(|(d, _)| *d <= HIT_PX)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, u)| *u)
}

/// Units whose middle is inside the box between corners `a` and `b`.
pub fn in_box(a: Vec2, b: Vec2, units: &[OnScreen]) -> Vec<OnScreen> {
    let rect = Rect::from_corners(a, b);
    units
        .iter()
        .filter(|u| rect.contains((u.feet + u.head) / 2.0))
        .copied()
        .collect()
}

fn segment_distance(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let t = if ab.length_squared() > 0.0 {
        ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
    } else {
        0.0
    };
    p.distance(a + ab * t)
}

/// What a left press became once released.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gesture {
    Click(Vec2),
    Box(Vec2, Vec2),
}

/// A box under `CLICK_SLOP_PX` that catches nobody is the click at its start; anything else stays as it is.
pub fn settle_gesture(
    gesture: Gesture,
    catches_nobody: impl FnOnce(Vec2, Vec2) -> bool,
) -> Gesture {
    match gesture {
        Gesture::Box(a, b) if a.distance(b) < CLICK_SLOP_PX && catches_nobody(a, b) => {
            Gesture::Click(a)
        }
        g => g,
    }
}

/// `POP3_DEBUG_SELECTION=1`: one log line per click, gesture and selection change.
fn debug_selection() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("POP3_DEBUG_SELECTION").is_ok_and(|v| v == "1"))
}

/// Left button press, from press to release.
#[derive(Resource, Default, Debug, Clone, PartialEq)]
pub struct Drag {
    start: Option<Vec2>,
    dragging: bool,
}

impl Drag {
    pub fn press(&mut self, at: Vec2) {
        *self = Drag {
            start: Some(at),
            dragging: false,
        };
    }

    /// Box corners while dragging.
    pub fn moved(&mut self, at: Vec2) -> Option<(Vec2, Vec2)> {
        let start = self.start?;
        self.dragging |= start.distance(at) > DRAG_PX;
        self.dragging.then_some((start, at))
    }

    pub fn release(&mut self, at: Vec2) -> Option<Gesture> {
        let gesture = match (self.start, self.moved(at)) {
            (_, Some((a, b))) => Some(Gesture::Box(a, b)),
            (Some(a), None) => Some(Gesture::Click(a)),
            _ => None,
        };
        *self = Drag::default();
        gesture
    }
}

#[derive(Component)]
struct SelectionBox;
#[derive(Component)]
struct CountLabel;

pub struct SelectionPlugin;

impl Plugin for SelectionPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Selection>()
            .init_resource::<Drag>()
            .init_resource::<PatrolSession>()
            .add_systems(Startup, spawn_overlays)
            .add_systems(
                Update,
                draw_overlays
                    .after(select_and_order)
                    .in_set(crate::menu::Gameplay),
            );
    }
}

fn spawn_overlays(
    mut commands: Commands,
    overlay: Single<Entity, With<crate::camera::OverlayCamera>>,
) {
    commands.spawn((
        SelectionBox,
        Node {
            position_type: PositionType::Absolute,
            border: UiRect::all(px(1)),
            ..default()
        },
        BorderColor::all(BOX_BORDER),
        BackgroundColor(BOX_FILL),
        GlobalZIndex(i32::MAX - 1),
        Pickable::IGNORE,
        Visibility::Hidden,
    ));
    commands.spawn((
        CountLabel,
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(14.0),
            ..default()
        },
        TextColor(Color::WHITE),
        TextShadow::default(),
        Node {
            position_type: PositionType::Absolute,
            ..default()
        },
        GlobalZIndex(i32::MAX),
        UiTargetCamera(*overlay),
        Pickable::IGNORE,
        Visibility::Hidden,
    ));
}

/// The player's selectable units on screen this frame.
pub fn on_screen(
    map: &game_core::map::GameMap,
    views: &Query<(&UnitView, &GlobalTransform, &Visibility)>,
    cam: (&Camera, &GlobalTransform),
) -> Vec<OnScreen> {
    views
        .iter()
        .filter(|(_, _, vis)| **vis != Visibility::Hidden)
        .filter_map(|(view, gt, _)| {
            let u = map
                .unit(view.0)
                .filter(|u| !super::hidden_inside(map, u))
                .and_then(selectable)?;
            let feet = cam.0.world_to_viewport(cam.1, gt.translation()).ok()?;
            let head = cam
                .0
                .world_to_viewport(cam.1, gt.translation() + gt.up() * UNIT_HEIGHT)
                .ok()?;
            Some(OnScreen::new(u, feet, head))
        })
        .collect()
}

/// `Selection` and its in-progress patrol build together, as one system parameter (Bevy's own system
/// functions cap how many it accepts; `select_and_order` already needs every one of the others).
#[derive(SystemParam)]
pub(super) struct SelectionInput<'w> {
    clicked: ResMut<'w, crate::hover_brackets::JustClicked>,
    time: Res<'w, Time>,
    selection: ResMut<'w, Selection>,
    patrol: ResMut<'w, PatrolSession>,
    ordered: MessageWriter<'w, crate::audio_cues::Ordered>,
}

/// Left/right mouse and P/X: selection changes and orders to the selection.
#[allow(clippy::too_many_arguments)]
pub(super) fn select_and_order(
    shortcuts: crate::keymap::Shortcuts,
    mut schedule: ResMut<super::GameSchedule>,
    mouse: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window>,
    cams: Query<(&Camera, &GlobalTransform), With<crate::camera::GameCamera>>,
    views: Query<(&UnitView, &GlobalTransform, &Visibility)>,
    ui: Query<&Interaction>,
    params: Res<CurveParamsRes>,
    rig: Res<CameraRig>,
    map: Res<CurrentMap>,
    mut sel: SelectionInput,
    mut drag: ResMut<Drag>,
    (spell, panel): (Res<crate::hud::spells::SelectedSpell>, Res<PanelArea>),
    blueprint: Res<crate::blueprint::Blueprint>,
    tree: Res<crate::nature::HoveredTree>,
    hovered: Res<crate::hover::Hovered>,
) {
    let selection = &mut sel.selection;
    let patrol_session = &mut sel.patrol;
    let before = selection.units.clone();
    // Changed only when someone leaves it: the right-click query (`tooltip`) tells a selection just made or dropped.
    selection.bypass_change_detection().retain(&map.0.units);
    if selection.units != before {
        selection.set_changed();
        patrol_session.0 = None;
        if debug_selection() {
            for id in before.iter().filter(|id| !selection.units.contains(id)) {
                match map.0.unit(*id) {
                    Some(u) => info!(
                        "selection: dropped {id:?} {:?} alive={} locked={} thrown={} action={:?} motion={:?}",
                        u.kind,
                        u.is_alive(),
                        u.locked(),
                        u.thrown(),
                        u.action,
                        u.motion
                    ),
                    None => info!("selection: dropped {id:?}, gone from the map"),
                }
            }
        }
    }
    let frame_start = selection.units.clone();
    let cursor = windows.iter().next().and_then(Window::cursor_position);
    let over_ui = ui.iter().any(|i| *i != Interaction::None);
    let on_map = cursor.filter(|c| {
        panel.on_map(*c)
            && !over_ui
            && spell.0.is_none()
            && !blueprint.is_active()
            && rig.globe.is_none()
    });
    let crate::keymap::Mods {
        ctrl: add,
        shift,
        alt,
    } = shortcuts.mods();
    let mut moves = Vec::new();
    // Shift + right click removes what is under the cursor (a camp fire) and keeps the selection; a plain right
    // click deselects, and with nothing selected queries what is under the cursor instead (`tooltip`), unmasking an
    // enemy spy passing for one of the player's. In the planet
    // view a right click zooms in and a left drag turns the globe instead (`camera::zoom_in_at_click`, `globe_input`).
    if let (true, Some(c)) = (mouse.just_pressed(MouseButton::Right), on_map) {
        let ray = cams
            .iter()
            .next()
            .and_then(|cam| cam.0.viewport_to_world(cam.1, c).ok());
        let ground = ray.and_then(|r| {
            pick_ground(&map.0.terrain, rig.focus, &params.0, r.origin, *r.direction)
        });
        match ground.and_then(|cell| shift_right_click(&map.0, world_units(cell), shift)) {
            Some(command) => moves.push(command),
            None if !selection.units.is_empty() => {
                selection.clear();
                patrol_session.0 = None;
            }
            None => moves.extend(super::spy::reveal_click(&map.0, hovered.0, PLAYER)),
        }
    }
    if let (true, Some(c)) = (mouse.just_pressed(MouseButton::Left), on_map) {
        drag.press(c);
    }
    if debug_selection() {
        if mouse.just_pressed(MouseButton::Left) {
            info!(
                "selection: left press at {cursor:?} on_map={} over_ui={over_ui} spell={:?} blueprint={}",
                on_map.is_some(),
                spell.0,
                blueprint.is_active()
            );
        }
        if mouse.just_pressed(MouseButton::Right) {
            info!(
                "selection: right press at {cursor:?} on_map={} tree={:?}",
                on_map.is_some(),
                tree.tree
            );
        }
    }
    let gesture = match cursor {
        Some(c) if mouse.just_released(MouseButton::Left) => drag.release(c),
        Some(c) => {
            drag.moved(c);
            None
        }
        None => None,
    };
    let mut orders = Vec::new();
    let mut ordered = false;
    if let Some(cam) = gesture.and_then(|_| cams.iter().next()) {
        let units = on_screen(&map.0, &views, cam);
        let settled = gesture.map(|g| settle_gesture(g, |a, b| in_box(a, b, &units).is_empty()));
        if debug_selection() {
            let hit = match settled {
                Some(Gesture::Click(c)) => {
                    format!("unit under cursor {:?}", unit_at(c, &units).map(|u| u.id))
                }
                Some(Gesture::Box(a, b)) => format!(
                    "box catches {:?}",
                    in_box(a, b, &units)
                        .iter()
                        .map(|u| u.id)
                        .collect::<Vec<_>>()
                ),
                None => String::new(),
            };
            info!(
                "selection: left release {gesture:?} -> {settled:?}, {hit}, ctrl={add} shift={shift} alt={alt}"
            );
        }
        match settled {
            Some(Gesture::Box(a, b)) => {
                selection.select_box(&in_box(a, b, &units), add);
                patrol_session.0 = None;
            }
            Some(Gesture::Click(c)) => match unit_at(c, &units) {
                Some(u) => {
                    selection.click(u.id, add);
                    patrol_session.0 = None;
                }
                None => {
                    let ray = cam.0.viewport_to_world(cam.1, c).ok();
                    let at = ray
                        .and_then(|r| {
                            pick_ground(
                                &map.0.terrain,
                                rig.focus,
                                &params.0,
                                r.origin,
                                *r.direction,
                            )
                        })
                        .map(world_units);
                    if let Some(command) = shift.then(|| eject_click(&map.0, hovered.0)).flatten() {
                        moves = vec![command];
                    } else if add && alt && !selection.units.is_empty() {
                        moves =
                            patrol_click(&map.0, &selection.units, patrol_session, hovered.0, at);
                    } else if let Some(people) = crew_click(&map.0, &selection.units, hovered.0) {
                        // One of the player's buildings wins over a tree in front of or behind it; a building or a
                        // totem is clicked anywhere on its model (as hovered), not only on its footprint.
                        selection.units = people;
                        patrol_session.0 = None;
                    } else if let Some(orders) = vehicle_click(&map.0, &selection.units, hovered.0)
                    {
                        moves = orders;
                    } else if let Some(orders) = attack_click(&map.0, &selection.units, hovered.0) {
                        sel.clicked.0 = hovered.0.map(|t| (t, sel.time.elapsed_secs()));
                        moves = orders;
                    } else if let Some(reveal) = super::spy::reveal_click(&map.0, hovered.0, PLAYER)
                    {
                        moves = vec![reveal];
                    } else if let Some(orders) = hovered_site(&map.0, hovered.0)
                        .or(at)
                        .and_then(|at| building_click(&map.0, &selection.units, at))
                    {
                        moves = orders;
                    } else if let Some(i) = tree.tree {
                        moves = map.0.cut_orders(PLAYER, &selection.units, i);
                    } else if let Some(at) = at {
                        moves = match map.0.wood_at(at) {
                            Some(pile) => map.0.pick_orders(PLAYER, &selection.units, pile),
                            None => ground_click(&map.0, &selection.units, at),
                        };
                    }
                    if add {
                        moves = chained(moves);
                    }
                    ordered |= !moves.is_empty() && !selection.units.is_empty();
                }
            },
            None => {}
        }
    }
    if shortcuts.just_pressed(crate::keymap::Shortcut::Stop) {
        orders.push(Order::Stop);
    }
    if shortcuts.just_pressed(crate::keymap::Shortcut::ReleasePatrol) && !selection.units.is_empty()
    {
        moves.push(Command::ReleasePatrol {
            player: PLAYER,
            units: selection.units.clone(),
        });
    }
    if shortcuts.just_pressed(crate::keymap::Shortcut::Guard) {
        let (commands, clear) = guard_press(&map.0, &selection.units);
        moves.extend(commands);
        if clear {
            selection.clear();
        }
    }
    ordered |= !orders.is_empty() && !selection.units.is_empty();
    if debug_selection()
        && (selection.units != frame_start || !moves.is_empty() || !orders.is_empty())
    {
        let describe = |ids: &[UnitId]| {
            ids.iter()
                .map(|&id| format!("{id:?}:{:?}", map.0.unit(id).map(|u| u.kind)))
                .collect::<Vec<_>>()
                .join(" ")
        };
        info!(
            "selection: [{}] -> [{}], {} commands, ordered={ordered}",
            describe(&frame_start),
            describe(&selection.units),
            moves.len() + orders.len()
        );
    }
    if ordered {
        sel.ordered.write(crate::audio_cues::Ordered);
    }
    let selection = &sel.selection;
    let commands = orders
        .into_iter()
        .flat_map(|order| selection.commands(order));
    let commands: Vec<Command> = if add {
        chained(commands.collect())
    } else {
        commands.collect()
    };
    for command in moves.into_iter().chain(commands) {
        schedule.issue(command);
    }
}

/// Where a click on the hovered building or totem lands (world units): its centre.
pub fn hovered_site(
    map: &game_core::map::GameMap,
    hovered: Option<crate::hover::HoverTarget>,
) -> Option<(u16, u16)> {
    match hovered? {
        crate::hover::HoverTarget::Building(id) => map.building(id).map(|b| b.centre()),
        crate::hover::HoverTarget::Totem(id) => map.totem(id).map(|t| (t.x, t.z)),
        _ => None,
    }
}

/// Where a spell aimed at the ground should land (world units) when the cursor has something highlit: its
/// current position, read fresh every frame so a cast follows the mouse onto and off of it, but never tracked
/// afterwards once cast — a moving target just happens to be wherever it was the moment the click landed, not
/// homed in on. Broader than `hovered_site` (also a unit, vehicle, wood pile or tree — everything `Hoverable`
/// gives a halo, `hover.rs`): that one stays narrow because it also resolves a left-click's move/work order,
/// where a tree or a unit under the cursor already has its own, different click handling (`units/mod.rs`'s
/// `tree.tree`/`unit_at`) that must run first. A swamp has no single point to aim at (`HoverTarget::Swamp`'s own
/// "no halo" comment): falls through to `None`, the ground under the cursor instead. A building stands for its own
/// middle, inside its walls, never its door (rev/spells.md "A hovered building"): a strike there finds it.
pub fn hovered_aim_point(
    map: &game_core::map::GameMap,
    hovered: Option<crate::hover::HoverTarget>,
) -> Option<(u16, u16)> {
    match hovered? {
        // One of the player's own inside a building or a vehicle stands for it (rev/spells.md "Range" [exe]).
        crate::hover::HoverTarget::Unit(id) => map.unit(id).map(|u| {
            let own = u.owner == PLAYER;
            let house = u
                .inside
                .filter(|_| own)
                .and_then(|i| map.building(i.building));
            let ride = u.aboard.filter(|_| own).and_then(|v| map.vehicle(v));
            match (house, ride) {
                (Some(b), _) => b.middle(),
                (_, Some(v)) => (v.x, v.z),
                _ => (u.x, u.z),
            }
        }),
        crate::hover::HoverTarget::Vehicle(id) => map.vehicle(id).map(|v| (v.x, v.z)),
        crate::hover::HoverTarget::Wood(i) => map.wood.get(i).map(|w| (w.x, w.z)),
        crate::hover::HoverTarget::Tree(i) => map.trees.get(i).map(|t| (t.x, t.z)),
        crate::hover::HoverTarget::Building(id) => map.building(id).map(|b| b.middle()),
        other => hovered_site(map, Some(other)),
    }
}

/// The people aboard the player's vehicle under the cursor, for a left click on it with nothing selected: they
/// get selected (then a click elsewhere moves their vehicle). None otherwise.
pub fn crew_click(
    map: &game_core::map::GameMap,
    selected: &[UnitId],
    hovered: Option<crate::hover::HoverTarget>,
) -> Option<Vec<UnitId>> {
    let crate::hover::HoverTarget::Vehicle(id) = hovered? else {
        return None;
    };
    let v = map
        .vehicle(id)
        .filter(|v| v.owner == PLAYER && !v.passengers.is_empty() && selected.is_empty())?;
    Some(v.passengers.clone())
}

/// Commands for a left click on the vehicle under the cursor with `selected` units: those not aboard it get on
/// (`Order::Board`). None when it is not a vehicle, or all of them are aboard it.
pub fn vehicle_click(
    map: &game_core::map::GameMap,
    selected: &[UnitId],
    hovered: Option<crate::hover::HoverTarget>,
) -> Option<Vec<Command>> {
    let crate::hover::HoverTarget::Vehicle(vehicle) = hovered? else {
        return None;
    };
    let boarding = selected
        .iter()
        .filter_map(|&id| map.unit(id))
        .filter(|u| u.owner == PLAYER && u.is_alive() && u.aboard != Some(vehicle));
    let orders: Vec<Command> = boarding
        .map(|u| Command::OrderUnit {
            player: PLAYER,
            unit: u.id,
            order: Order::Board { vehicle },
        })
        .collect();
    (!orders.is_empty()).then_some(orders)
}

/// Commands for Ctrl+Alt + left click with `selected` units (non-empty, checked by the caller): a unit
/// under the cursor (`hovered`) sets/adds an attack-type point, else `at` (the ground under the
/// cursor) a move-type one. `session` decides the first point of a new sequence (`SetPatrol`/
/// `SetPatrolTarget`, replacing) from a later one (`AddPatrolPoint`/`AddPatrolTargetPoint`, appending):
/// a different selection from what it last recorded is always a fresh first point (units.md "Patrol
/// orders"). Building targets are not resolved here yet (scope decision, docs/todo/tick.md "Order model").
pub fn patrol_click(
    map: &game_core::map::GameMap,
    selected: &[UnitId],
    session: &mut PatrolSession,
    hovered: Option<crate::hover::HoverTarget>,
    at: Option<(u16, u16)>,
) -> Vec<Command> {
    let mut units = selected.to_vec();
    units.sort();
    units.dedup();
    let first = session.0.as_ref() != Some(&units);
    session.0 = Some(units.clone());
    let target = match hovered {
        Some(crate::hover::HoverTarget::Unit(id)) => map.unit(id).map(|u| Target::Unit(u.id)),
        _ => None,
    };
    match (target, at) {
        (Some(target), _) if first => vec![Command::SetPatrolTarget {
            player: PLAYER,
            units,
            target,
        }],
        (Some(target), _) => vec![Command::AddPatrolTargetPoint {
            player: PLAYER,
            units,
            target,
        }],
        (None, Some(at)) if first => vec![Command::SetPatrol {
            player: PLAYER,
            units,
            at,
        }],
        (None, Some(at)) => vec![Command::AddPatrolPoint {
            player: PLAYER,
            units,
            at,
        }],
        (None, None) => Vec::new(),
    }
}

/// Commands for a left click on the enemy person or building under the cursor (`hovered`) with `selected` units:
/// those that may attack it go for it. None when none may, or when nothing of an enemy is under the cursor.
pub fn attack_click(
    map: &game_core::map::GameMap,
    selected: &[UnitId],
    hovered: Option<crate::hover::HoverTarget>,
) -> Option<Vec<Command>> {
    let target = match hovered? {
        crate::hover::HoverTarget::Unit(id) => Target::Unit(map.unit(id)?.id),
        crate::hover::HoverTarget::Building(id) => Target::Building(map.building(id)?.id),
        _ => return None,
    };
    let attackers = selected
        .iter()
        .filter_map(|&id| map.unit(id))
        .filter(|u| map.attack_goal(u, target).is_some());
    let orders: Vec<Command> = attackers
        .map(|u| Command::OrderUnit {
            player: PLAYER,
            unit: u.id,
            order: Order::Attack { target },
        })
        .collect();
    (!orders.is_empty()).then_some(orders)
}

/// `G` (rev/ui.md "Guard the shaman"): any non-shaman unit in `selected` escorts the shaman
/// (`Order::Guard`), and the caller should clear the selection, matching the original auto-deselecting them
/// once given the order; nothing but her, or nothing at all, instead stops every one of the player's own units
/// currently guarding (`Command::CancelGuard`), and the selection stays as it is.
fn guard_press(map: &game_core::map::GameMap, selected: &[UnitId]) -> (Vec<Command>, bool) {
    let followers: Vec<UnitId> = selected
        .iter()
        .copied()
        .filter(|&id| {
            map.unit(id)
                .is_some_and(|u| u.kind != game_core::unit::UnitKind::Shaman)
        })
        .collect();
    if followers.is_empty() {
        (vec![Command::CancelGuard { player: PLAYER }], false)
    } else {
        (
            followers
                .into_iter()
                .map(|unit| Command::OrderUnit {
                    player: PLAYER,
                    unit,
                    order: Order::Guard,
                })
                .collect(),
            true,
        )
    }
}

/// The command for Shift + left click on one of the player's buildings or vehicles (shortcuts.md "Buildings": "one
/// follower comes out", "Vehicles": "one follower gets out"), independent of the current selection: its own
/// lowest-id occupant is sent out (`Command::Eject`, `Command::GetOffOne`). None elsewhere, or on another player's.
pub fn eject_click(
    map: &game_core::map::GameMap,
    hovered: Option<crate::hover::HoverTarget>,
) -> Option<Command> {
    match hovered? {
        crate::hover::HoverTarget::Building(id) => {
            let b = map.building(id).filter(|b| b.owner == PLAYER)?;
            Some(Command::Eject {
                player: PLAYER,
                building: b.id,
            })
        }
        crate::hover::HoverTarget::Vehicle(id) => {
            map.vehicle(id).filter(|v| v.commander() == PLAYER)?;
            Some(Command::GetOffOne {
                player: PLAYER,
                vehicle: id,
            })
        }
        _ => None,
    }
}

/// Commands for a left click at `at` (world units) on one of the player's buildings with `selected`
/// units: braves work on it while it is still to build; a built hut takes followers in to rest; on a
/// vault of knowledge, the selected shaman goes to pray at it; on a totem, the selected units that
/// may pray there. None elsewhere, or with nothing selected.
pub fn building_click(
    map: &game_core::map::GameMap,
    selected: &[UnitId],
    at: (u16, u16),
) -> Option<Vec<Command>> {
    if selected.is_empty() {
        return None;
    }
    if let Some(site) = map.site_at(PLAYER, at) {
        return Some(map.build_orders(PLAYER, selected, site));
    }
    if let Some(orders) = map
        .totem_at(at)
        .map(|totem| map.totem_orders(PLAYER, selected, totem))
        .filter(|o| !o.is_empty())
    {
        return Some(orders);
    }
    if let Some(orders) = map
        .vault_at(at)
        .map(|vault| map.worship_orders(PLAYER, selected, vault))
        .filter(|o| !o.is_empty())
    {
        return Some(orders);
    }
    map.shelter_at(PLAYER, at)
        .map(|house| map.enter_orders(PLAYER, selected, house))
}

/// Commands for a left click on the ground at `at` (world units) with `selected` units: they go
/// round the player's camp fire there, else walk there (those aboard a vehicle take it there, `move_orders`).
pub fn ground_click(
    map: &game_core::map::GameMap,
    selected: &[UnitId],
    at: (u16, u16),
) -> Vec<Command> {
    match map.campfire_at(at).filter(|f| f.owner == PLAYER) {
        _ if selected.is_empty() => Vec::new(),
        Some(fire) => map.gather(PLAYER, selected, fire.id),
        None => map.move_orders(PLAYER, selected, at),
    }
}

/// The same orders, chained after each unit's current ones instead of replacing them (Ctrl).
pub fn chained(commands: Vec<Command>) -> Vec<Command> {
    commands
        .into_iter()
        .map(|c| match c {
            Command::OrderUnit {
                player,
                unit,
                order,
            } => Command::QueueOrder {
                player,
                unit,
                order,
            },
            other => other,
        })
        .collect()
}

/// The command of a right click on the ground at `at` (world units) with Shift held (`shift`):
/// putting out the player's camp fire there, else cancelling the player's plan (not flat yet) there.
/// None otherwise (a plain right click deselects).
pub fn shift_right_click(
    map: &game_core::map::GameMap,
    at: (u16, u16),
    shift: bool,
) -> Option<Command> {
    if !shift {
        return None;
    }
    if let Some(fire) = map.campfire_at(at).filter(|f| f.owner == PLAYER) {
        return Some(Command::RemoveCampfire {
            player: PLAYER,
            at: fire.centre(),
        });
    }
    let plan = |b: &&game_core::building::Building| {
        b.owner == PLAYER && b.stage() == game_core::building::Stage::Blueprint && b.covers(at, 0)
    };
    map.buildings
        .iter()
        .find(plan)
        .map(|_| Command::CancelBuilding { player: PLAYER, at })
}

/// Draws the drag box and the selected count next to the cursor.
#[allow(clippy::type_complexity)]
fn draw_overlays(
    windows: Query<&Window>,
    selection: Res<Selection>,
    mut drag: ResMut<Drag>,
    mut boxes: Query<(&mut Node, &mut Visibility), (With<SelectionBox>, Without<CountLabel>)>,
    mut labels: Query<(&mut Text, &mut Node, &mut Visibility), With<CountLabel>>,
) {
    let cursor = windows.iter().next().and_then(Window::cursor_position);
    let corners = cursor.and_then(|c| drag.bypass_change_detection().moved(c));
    for (mut node, mut vis) in &mut boxes {
        match corners.map(|(a, b)| Rect::from_corners(a, b)) {
            Some(r) => {
                (node.left, node.top, node.width, node.height) =
                    (px(r.min.x), px(r.min.y), px(r.width()), px(r.height()));
                *vis = Visibility::Inherited;
            }
            None => *vis = Visibility::Hidden,
        }
    }
    let count = selection.units.len();
    for (mut text, mut node, mut vis) in &mut labels {
        match cursor.filter(|_| count > 1) {
            Some(c) => {
                text.0 = count.to_string();
                (node.left, node.top) = (px(c.x + 30.0), px(c.y + 20.0));
                *vis = Visibility::Inherited;
            }
            None => *vis = Visibility::Hidden,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::id::Id;

    fn at(id: u32, x: f32) -> OnScreen {
        OnScreen {
            id: Id::from_raw(id),
            feet: Vec2::new(x, 100.0),
            head: Vec2::new(x, 70.0),
            depth: 0.0,
        }
    }

    fn sel(units: &[UnitId]) -> Selection {
        Selection {
            units: units.to_vec(),
        }
    }

    #[test]
    fn a_click_on_an_enemy_sends_the_selected_fighters_at_it() {
        use crate::hover::HoverTarget;
        use game_core::unit::UnitKind;
        let mut map = game_core::map::GameMap::sandbox_units();
        let mine = |k: UnitKind| {
            map.units
                .iter()
                .find(|u| u.owner == PLAYER && u.kind == k)
                .unwrap()
                .id
        };
        let (brave, warrior) = (mine(UnitKind::Brave), mine(UnitKind::Warrior));
        let enemy = map
            .units
            .iter()
            .position(|u| u.owner != PLAYER && u.kind == UnitKind::Brave)
            .unwrap();
        let target = Target::Unit(map.units[enemy].id);
        let on_enemy = Some(HoverTarget::Unit(map.units[enemy].id));
        let orders = attack_click(&map, &[brave, warrior], on_enemy).unwrap();
        assert_eq!(
            orders,
            [brave, warrior].map(|unit| Command::OrderUnit {
                player: PLAYER,
                unit,
                order: Order::Attack { target }
            })
        );
        assert_eq!(
            attack_click(&map, &[warrior], Some(HoverTarget::Unit(brave))),
            None,
            "not its own"
        );
        assert_eq!(attack_click(&map, &[], on_enemy), None);
        map.units[enemy].kind = UnitKind::Wildman;
        assert_eq!(
            attack_click(&map, &[brave], on_enemy),
            None,
            "never a wildman: the click is a plain move (attack.rs)"
        );
    }

    #[test]
    fn guard_press_orders_non_shaman_selected_units_and_clears_or_else_cancels_every_guard() {
        use game_core::unit::UnitKind;
        let map = game_core::map::GameMap::sandbox_units();
        let shaman = map.shaman_of(PLAYER).unwrap().id;
        let braves: Vec<_> = map
            .units
            .iter()
            .filter(|u| u.owner == PLAYER && u.kind == UnitKind::Brave)
            .map(|u| u.id)
            .take(2)
            .collect();
        let (commands, clear) = guard_press(&map, &braves);
        assert_eq!(
            commands,
            braves
                .iter()
                .map(|&unit| Command::OrderUnit {
                    player: PLAYER,
                    unit,
                    order: Order::Guard
                })
                .collect::<Vec<_>>()
        );
        assert!(clear, "auto-deselects, matching the original");
        let (commands, clear) = guard_press(&map, &[shaman]);
        assert_eq!(
            commands,
            vec![Command::CancelGuard { player: PLAYER }],
            "nothing but her: stop guarding instead"
        );
        assert!(!clear);
        let (commands, clear) = guard_press(&map, &[]);
        assert_eq!(
            commands,
            vec![Command::CancelGuard { player: PLAYER }],
            "nothing selected: stop guarding"
        );
        assert!(!clear);
        let mixed: Vec<_> = braves.iter().copied().chain([shaman]).collect();
        let (commands, clear) = guard_press(&map, &mixed);
        assert_eq!(
            commands,
            braves
                .iter()
                .map(|&unit| Command::OrderUnit {
                    player: PLAYER,
                    unit,
                    order: Order::Guard
                })
                .collect::<Vec<_>>(),
            "her own selection is dropped, the rest still guard"
        );
        assert!(clear);
    }

    #[test]
    fn patrol_click_sets_the_first_point_then_adds_for_the_same_selection() {
        use game_core::unit::UnitKind;
        let map = game_core::map::GameMap::sandbox_units();
        let mut ids: Vec<UnitId> = map
            .units
            .iter()
            .filter(|u| u.owner == PLAYER && u.kind == UnitKind::Brave)
            .map(|u| u.id)
            .collect();
        ids.sort();
        let mut session = PatrolSession::default();
        let first = patrol_click(&map, &ids, &mut session, None, Some((10, 20)));
        assert_eq!(
            first,
            [Command::SetPatrol {
                player: PLAYER,
                units: ids.clone(),
                at: (10, 20)
            }]
        );
        let second = patrol_click(&map, &ids, &mut session, None, Some((30, 40)));
        assert_eq!(
            second,
            [Command::AddPatrolPoint {
                player: PLAYER,
                units: ids.clone(),
                at: (30, 40)
            }]
        );
        assert_eq!(
            patrol_click(&map, &ids, &mut session, None, None),
            Vec::new(),
            "nothing under the cursor at all"
        );
    }

    #[test]
    fn patrol_click_on_an_enemy_sets_an_attack_point() {
        use crate::hover::HoverTarget;
        use game_core::unit::UnitKind;
        let map = game_core::map::GameMap::sandbox_units();
        let brave = map
            .units
            .iter()
            .find(|u| u.owner == PLAYER && u.kind == UnitKind::Brave)
            .unwrap()
            .id;
        let enemy = map.units.iter().find(|u| u.owner != PLAYER).unwrap().id;
        let target = Target::Unit(enemy);
        let mut session = PatrolSession::default();
        let commands = patrol_click(
            &map,
            &[brave],
            &mut session,
            Some(HoverTarget::Unit(enemy)),
            Some((1, 2)),
        );
        assert_eq!(
            commands,
            [Command::SetPatrolTarget {
                player: PLAYER,
                units: vec![brave],
                target
            }],
            "a unit under the cursor wins over the ground"
        );
    }

    #[test]
    fn patrol_click_starts_fresh_once_the_session_is_cleared_even_for_the_same_group() {
        let ids = vec![Id::from_raw(1), Id::from_raw(2)];
        let map = game_core::map::GameMap::sandbox_units();
        let mut session = PatrolSession::default();
        patrol_click(&map, &ids, &mut session, None, Some((10, 20)));
        session.0 = None;
        let commands = patrol_click(&map, &ids, &mut session, None, Some((30, 40)));
        assert_eq!(
            commands,
            [Command::SetPatrol {
                player: PLAYER,
                units: ids,
                at: (30, 40)
            }],
            "a fresh sequence, not appended"
        );
    }

    #[test]
    fn a_flung_unit_is_not_selectable_and_leaves_the_selection() {
        let mut units = vec![Unit::new(
            Id::from_raw(4),
            PLAYER,
            game_core::unit::UnitKind::Brave,
            (0, 0),
        )];
        assert!(selectable(&units[0]).is_some());
        let mut sel = sel(&[Id::from_raw(4)]);
        units[0].action = game_core::unit::Action::Tumbling;
        assert!(selectable(&units[0]).is_none());
        sel.retain(&units);
        assert!(sel.units.is_empty());
    }

    #[test]
    fn tooltip_clicks_add_to_the_selection() {
        let mut sel = Selection {
            units: vec![Id::from_raw(7)],
        };
        sel.add(Id::from_raw(3));
        sel.add(Id::from_raw(5));
        sel.add(Id::from_raw(3));
        assert_eq!(
            sel.units,
            [7, 3, 5].map(Id::from_raw),
            "added once each, the others kept"
        );
    }

    #[test]
    fn ground_clicks_on_a_camp_fire() {
        use game_core::unit::Order;
        let map = game_core::map::GameMap::sandbox_buildings();
        let fire = map.campfires[0].centre();
        let brave = map
            .units
            .iter()
            .find(|u| u.kind == game_core::unit::UnitKind::Brave && u.campfire().is_none())
            .unwrap()
            .id;
        assert!(
            matches!(
                ground_click(&map, &[brave], fire)[..],
                [Command::OrderUnit {
                    order: Order::Campfire { .. },
                    ..
                }]
            ),
            "go round it"
        );
        assert!(ground_click(&map, &[], fire).is_empty());
        let away = (fire.0, fire.1.wrapping_add(5 * 512));
        assert!(matches!(
            ground_click(&map, &[brave], away)[..],
            [Command::OrderUnit {
                order: Order::MoveTo { .. },
                ..
            }]
        ));
        assert_eq!(
            shift_right_click(&map, (fire.0 + 100, fire.1), true),
            Some(Command::RemoveCampfire {
                player: PLAYER,
                at: fire
            }),
            "anywhere in its cell"
        );
        assert_eq!(
            shift_right_click(&map, fire, false),
            None,
            "without Shift: deselect"
        );
        assert_eq!(shift_right_click(&map, away, true), None, "no fire there");
    }

    #[test]
    fn ground_clicks_on_a_plan_send_braves_to_build_shift_right_click_cancels_it() {
        let mut map = game_core::map::GameMap::sandbox_buildings();
        let site = map
            .place_building(
                PLAYER,
                game_core::building::BuildingKind::Hut { size: 1 },
                (88 * 512, 64 * 512),
                0,
            )
            .and_then(|id| map.building_index(id))
            .unwrap();
        let centre = map.buildings[site].centre();
        let brave = map
            .units
            .iter()
            .find(|u| u.kind == game_core::unit::UnitKind::Brave && u.campfire().is_none())
            .unwrap()
            .id;
        assert!(matches!(
            building_click(&map, &[brave], centre).unwrap()[..],
            [Command::OrderUnit {
                order: Order::Build {
                    site: (45056, 32768)
                },
                ..
            }]
        ));
        assert_eq!(building_click(&map, &[], centre), None, "nothing selected");
        let hut = map
            .buildings
            .iter()
            .find(|b| {
                b.owner == PLAYER
                    && b.kind == game_core::building::BuildingKind::Hut { size: 2 }
                    && b.stage() == game_core::building::Stage::Built
            })
            .unwrap();
        let (hut_site, hut_centre) = ((hut.x, hut.z), hut.centre());
        assert!(
            matches!(building_click(&map, &[brave], hut_centre).unwrap()[..], [Command::OrderUnit { order: Order::Enter { site }, .. }] if site == hut_site),
            "a built hut: rest inside"
        );
        assert_eq!(
            shift_right_click(&map, centre, true),
            Some(Command::CancelBuilding {
                player: PLAYER,
                at: centre
            })
        );
        assert_eq!(shift_right_click(&map, centre, false), None);
        map.buildings[site].flat = true;
        assert_eq!(
            shift_right_click(&map, centre, true),
            None,
            "flat: no more a plan"
        );
    }

    #[test]
    fn eject_click_targets_the_hovered_building_regardless_of_the_selection() {
        use crate::hover::HoverTarget;
        let map = game_core::map::GameMap::sandbox_buildings();
        let id = map
            .buildings
            .iter()
            .find(|b| {
                b.owner == PLAYER
                    && b.kind == game_core::building::BuildingKind::Hut { size: 1 }
                    && b.stage() == game_core::building::Stage::Built
            })
            .unwrap()
            .id;
        assert_eq!(
            eject_click(&map, Some(HoverTarget::Building(id))),
            Some(Command::Eject {
                player: PLAYER,
                building: id
            })
        );
        assert_eq!(eject_click(&map, None), None, "nothing hovered");
        let boats = game_core::map::GameMap::sandbox_vehicles();
        let mine = boats
            .vehicles
            .iter()
            .find(|(_, v)| v.owner == PLAYER)
            .map(|(id, _)| id)
            .unwrap();
        assert_eq!(
            eject_click(&boats, Some(HoverTarget::Vehicle(mine))),
            Some(Command::GetOffOne {
                player: PLAYER,
                vehicle: mine
            })
        );
        assert_eq!(
            eject_click(
                &map,
                Some(HoverTarget::Totem(game_core::id::Id::from_raw(0)))
            ),
            None,
            "not a building"
        );
        let enemy = map.buildings.iter().find(|b| b.owner != PLAYER).unwrap().id;
        assert_eq!(
            eject_click(&map, Some(HoverTarget::Building(enemy))),
            None,
            "not the player's own"
        );
    }

    #[test]
    fn a_click_on_a_hovered_totem_sends_the_selection_to_pray_there() {
        use crate::hover::HoverTarget;
        use game_core::unit::WorshipAt;
        let mut map = game_core::map::GameMap::sandbox_buildings();
        let site = (40 * 512, 40 * 512);
        let totem = map.add_totem(game_core::totem::Totem::new(
            game_core::totem::TotemKind::StoneHead,
            site,
        ));
        let brave = map
            .units
            .iter()
            .find(|u| u.owner == PLAYER && u.kind == game_core::unit::UnitKind::Brave)
            .unwrap()
            .id;
        assert_eq!(
            hovered_site(&map, Some(HoverTarget::Totem(totem))),
            Some(site)
        );
        assert_eq!(
            hovered_site(
                &map,
                Some(HoverTarget::Totem(game_core::id::Id::from_raw(
                    totem.raw() + 1
                )))
            ),
            None
        );
        assert_eq!(hovered_site(&map, Some(HoverTarget::Tree(0))), None);
        let orders = building_click(
            &map,
            &[brave],
            hovered_site(&map, Some(HoverTarget::Totem(totem))).unwrap(),
        )
        .unwrap();
        assert!(
            matches!(orders[..], [Command::OrderUnit { order: Order::Worship { at: WorshipAt::Totem { id } }, .. }] if id == totem)
        );
    }

    #[test]
    fn a_spell_aimed_at_a_highlit_unit_tree_wood_pile_or_vehicle_lands_on_it() {
        use crate::hover::HoverTarget;
        let mut map = game_core::map::GameMap::sandbox_units();
        map.wood.push(game_core::wood::WoodPiece::new(7000, 8000));
        let unit = &map.units[0];
        assert_eq!(
            hovered_aim_point(&map, Some(HoverTarget::Unit(unit.id))),
            Some((unit.x, unit.z))
        );
        let tree = &map.trees[0];
        assert_eq!(
            hovered_aim_point(&map, Some(HoverTarget::Tree(0))),
            Some((tree.x, tree.z))
        );
        assert_eq!(
            hovered_aim_point(&map, Some(HoverTarget::Wood(0))),
            Some((7000, 8000))
        );
        let &(vehicle, ref v) = map.vehicles.entries().next().unwrap();
        assert_eq!(
            hovered_aim_point(&map, Some(HoverTarget::Vehicle(vehicle))),
            Some((v.x, v.z))
        );
        assert_eq!(
            hovered_aim_point(
                &map,
                Some(HoverTarget::Unit(game_core::id::Id::from_raw(9999)))
            ),
            None,
            "gone: no fallback point of its own"
        );
        assert_eq!(hovered_aim_point(&map, None), None);
    }

    #[test]
    fn a_spell_aimed_at_a_highlit_building_lands_inside_its_walls() {
        use crate::hover::HoverTarget;
        let mut map = game_core::map::GameMap::sandbox_units();
        let hut = map.add_building(game_core::building::Building::new(
            game_core::building::BuildingKind::Hut { size: 1 },
            game_core::tribes::TribeId::Red,
            70 * 512,
            70 * 512,
            2,
        ));
        let at = hovered_aim_point(&map, Some(HoverTarget::Building(hut))).unwrap();
        let b = map.building(hut).unwrap();
        assert!(b.covers(at, 0) && at != b.door());
    }

    #[test]
    fn ctrl_chains_unit_orders_and_keeps_the_others() {
        let cmds = vec![
            Command::OrderUnit {
                player: PLAYER,
                unit: Id::from_raw(4),
                order: Order::Stop,
            },
            Command::RemoveCampfire {
                player: PLAYER,
                at: (1, 2),
            },
        ];
        assert_eq!(
            chained(cmds),
            [
                Command::QueueOrder {
                    player: PLAYER,
                    unit: Id::from_raw(4),
                    order: Order::Stop
                },
                Command::RemoveCampfire {
                    player: PLAYER,
                    at: (1, 2)
                }
            ]
        );
    }

    #[test]
    fn a_click_on_a_vehicle_boards_the_selection_or_selects_its_people() {
        use game_core::vehicle::{Vehicle, VehicleKind};
        let mut map = game_core::map::GameMap::sandbox_buildings();
        let boat = map.add_vehicle(Vehicle::new(
            VehicleKind::Boat,
            PLAYER,
            (64 * 512, 116 * 512),
            game_core::angle::Angle::ZERO,
        ));
        let braves: Vec<UnitId> = map
            .units
            .iter()
            .filter(|u| u.owner == PLAYER && u.kind == game_core::unit::UnitKind::Brave)
            .take(2)
            .map(|u| u.id)
            .collect();
        let on = Some(crate::hover::HoverTarget::Vehicle(boat));
        let orders = vehicle_click(&map, &braves, on).unwrap();
        assert_eq!(
            orders,
            braves
                .iter()
                .map(|&unit| Command::OrderUnit {
                    player: PLAYER,
                    unit,
                    order: Order::Board { vehicle: boat }
                })
                .collect::<Vec<_>>()
        );
        assert_eq!(vehicle_click(&map, &braves, None), None);
        assert_eq!(crew_click(&map, &[], on), None, "nobody aboard");
        let u = map.unit_mut(braves[0]).unwrap();
        u.aboard = Some(boat);
        map.vehicles.get_mut(boat).unwrap().seat(braves[0], PLAYER);
        assert_eq!(crew_click(&map, &[], on), Some(vec![braves[0]]));
        assert_eq!(
            crew_click(&map, &braves, on),
            None,
            "a selection boards instead"
        );
        assert_eq!(
            vehicle_click(&map, &braves[..1], on),
            None,
            "already aboard"
        );
        let moves = ground_click(&map, &braves[..1], (70 * 512, 118 * 512));
        assert_eq!(
            moves,
            vec![Command::MoveVehicle {
                player: PLAYER,
                vehicle: boat,
                to: (70 * 512, 118 * 512)
            }]
        );
    }

    #[test]
    fn click_replaces_and_ctrl_toggles() {
        let mut s = sel(&[1, 2].map(Id::from_raw));
        s.click(Id::from_raw(3), false);
        assert_eq!(s.units, [3].map(Id::from_raw));
        s.click(Id::from_raw(4), true);
        assert_eq!(s.units, [3, 4].map(Id::from_raw));
        s.click(Id::from_raw(3), true);
        assert_eq!(
            s.units,
            [4].map(Id::from_raw),
            "ctrl click on a selected unit removes it"
        );
    }

    #[test]
    fn box_replaces_or_adds_and_empty_keeps() {
        let mut s = sel(&[Id::from_raw(1)]);
        s.select_box(&[at(2, 0.0), at(3, 0.0)], false);
        assert_eq!(s.units, [2, 3].map(Id::from_raw));
        s.select_box(&[at(3, 0.0), at(4, 0.0)], true);
        assert_eq!(s.units, [2, 3, 4].map(Id::from_raw));
        s.select_box(&[], true);
        assert_eq!(s.units, [2, 3, 4].map(Id::from_raw));
        s.select_box(&[], false);
        assert_eq!(
            s.units,
            [2, 3, 4].map(Id::from_raw),
            "a box catching nobody keeps the selection"
        );
        s.select_box(&[at(2, 0.0)], false);
        s.select_only(Id::from_raw(9));
        assert_eq!(
            s.units,
            [9].map(Id::from_raw),
            "the panel preview selects the shaman alone"
        );
    }

    #[test]
    fn a_small_empty_box_is_the_click_it_wobbled_from() {
        let (a, near, far) = (
            Vec2::new(100.0, 100.0),
            Vec2::new(142.0, 114.0),
            Vec2::new(200.0, 160.0),
        );
        assert_eq!(
            settle_gesture(Gesture::Box(a, near), |_, _| true),
            Gesture::Click(a)
        );
        assert_eq!(
            settle_gesture(Gesture::Box(a, near), |_, _| false),
            Gesture::Box(a, near),
            "it caught someone"
        );
        assert_eq!(
            settle_gesture(Gesture::Box(a, far), |_, _| true),
            Gesture::Box(a, far),
            "a deliberate empty box"
        );
        assert_eq!(
            settle_gesture(Gesture::Click(a), |_, _| true),
            Gesture::Click(a)
        );
    }

    #[test]
    fn keeps_only_the_players_living_units() {
        use game_core::site::ReincarnationSite;
        use game_core::unit::Action;
        let mine = Unit::shaman(
            Id::from_raw(1),
            &ReincarnationSite::at_cell(PLAYER, (1, 1), 0),
        );
        let theirs = Unit::shaman(
            Id::from_raw(2),
            &ReincarnationSite::at_cell(game_core::tribes::TribeId::Red, (5, 5), 0),
        );
        let mut dead = Unit::shaman(
            Id::from_raw(3),
            &ReincarnationSite::at_cell(PLAYER, (1, 1), 0),
        );
        dead.action = Action::Dead {
            left: game_core::time::Countdown::new(game_core::time::Ticks::new(3)),
        };
        let mut s = sel(&[1, 2, 3, 4].map(Id::from_raw));
        s.retain(&[mine, theirs, dead]);
        assert_eq!(s.units, [1].map(Id::from_raw));
    }

    #[test]
    fn orders_go_to_each_selected_unit() {
        let cmds = sel(&[4, 7].map(Id::from_raw)).commands(Order::Stop);
        assert_eq!(
            cmds,
            [
                Command::OrderUnit {
                    player: PLAYER,
                    unit: Id::from_raw(4),
                    order: Order::Stop
                },
                Command::OrderUnit {
                    player: PLAYER,
                    unit: Id::from_raw(7),
                    order: Order::Stop
                }
            ]
        );
    }

    #[test]
    fn the_hover_is_the_frontmost_sprite_rectangle_holding_the_cursor() {
        let units = [at(1, 100.0).at_depth(9.0), at(2, 108.0).at_depth(5.0)];
        assert_eq!(
            unit_in_sprite(Vec2::new(104.0, 85.0), &units).map(|u| u.id),
            Some(Id::from_raw(2)),
            "both hold it: the nearer the camera"
        );
        assert_eq!(
            unit_in_sprite(Vec2::new(94.0, 85.0), &units).map(|u| u.id),
            Some(Id::from_raw(1))
        );
        assert_eq!(unit_in_sprite(Vec2::new(150.0, 85.0), &units), None);
    }

    #[test]
    fn picks_the_nearest_unit_line() {
        let units = [at(1, 100.0), at(2, 108.0)];
        assert_eq!(
            unit_at(Vec2::new(105.0, 85.0), &units).map(|u| u.id),
            Some(Id::from_raw(2))
        );
        assert_eq!(
            unit_at(Vec2::new(98.0, 63.0), &units).map(|u| u.id),
            Some(Id::from_raw(1)),
            "just over the head"
        );
        assert_eq!(unit_at(Vec2::new(150.0, 85.0), &units), None);
    }

    #[test]
    fn box_takes_units_whose_middle_is_inside() {
        let units = [at(1, 100.0), at(2, 200.0)];
        let ids = |v: Vec<OnScreen>| v.iter().map(|u| u.id.raw()).collect::<Vec<_>>();
        assert_eq!(
            ids(in_box(
                Vec2::new(150.0, 50.0),
                Vec2::new(90.0, 90.0),
                &units
            )),
            [1]
        );
        assert_eq!(
            ids(in_box(Vec2::new(0.0, 0.0), Vec2::new(300.0, 80.0), &units)),
            Vec::<u32>::new(),
            "middle at y=85"
        );
    }

    #[test]
    fn short_moves_are_clicks_longer_ones_boxes() {
        let mut d = Drag::default();
        assert_eq!(d.release(Vec2::ZERO), None, "release without press");
        d.press(Vec2::new(10.0, 10.0));
        assert_eq!(d.moved(Vec2::new(13.0, 12.0)), None);
        assert_eq!(
            d.release(Vec2::new(14.0, 10.0)),
            Some(Gesture::Click(Vec2::new(10.0, 10.0)))
        );
        d.press(Vec2::new(10.0, 10.0));
        assert!(d.moved(Vec2::new(40.0, 40.0)).is_some());
        assert_eq!(
            d.release(Vec2::new(12.0, 12.0)),
            Some(Gesture::Box(Vec2::new(10.0, 10.0), Vec2::new(12.0, 12.0))),
            "stays a box once dragged"
        );
    }
}
