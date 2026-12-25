//! Build tab: a 2 x 5 grid as the original's panel (`LAYOUT`): huts and towers, warrior and preacher (temple), spy and
//! firewarrior, boat and airship huts, the camp fire. A tile is the building's picture (the original's, our own icon
//! without the original files), described on hover. Left click on an available one picks it as the blueprint
//! (`crate::blueprint`, white border while picked); with people selected and Shift held, sends them into the player's
//! buildings of that kind (`GameMap::send_into`); right click looks at the player's next building of that kind, one
//! after the other.

use super::panel::{DARK_BROWN, ICON_ON_PANEL, INK, TabContent};
use crate::audio::{PlaySound, SoundCue};
use crate::blueprint::Plan;
use crate::ui_button::Interaction;
use crate::world::{CurrentMap, LevelList};
use bevy::prelude::*;
use game_core::build_book::{BuildAvailability, BuildBook, BuildSlot};
use game_core::building::BuildingKind;
use game_core::map::GameMap;
use game_core::send_in::Destination;

/// A cell of the grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    Building(BuildingKind),
    Campfire,
    Empty,
}

/// The grid, row by row, as the original's panel.
pub const LAYOUT: [[Cell; 2]; 5] = {
    use BuildingKind::*;
    [
        [Cell::Building(Hut { size: 1 }), Cell::Building(DrumTower)],
        [Cell::Building(WarriorTraining), Cell::Building(Temple)],
        [
            Cell::Building(SpyTraining),
            Cell::Building(FirewarriorTraining),
        ],
        [Cell::Building(BoatHut), Cell::Building(AirshipHut)],
        [Cell::Campfire, Cell::Empty],
    ]
};

/// The panel's building pictures in `hfx0-0.dat`, 9 each in the cursor's order (`virtual_cursor::plan_sprite`: hut,
/// drum tower, warrior, firewarrior, temple, spy, boat hut, airship hut, camp fire), drawn untinted
/// (rev/ui.md "Build panel building buttons"): the dark carved one of an available building, its bright
/// one while hovered or pressed.
pub const PICTURES: usize = 1028;
pub const HOVERED_PICTURES: usize = 1046;
/// A plan's picture without the original files, under `assets/`; None for kinds that are never built.
pub fn generated_picture_asset(plan: Plan) -> Option<String> {
    let name = match plan {
        Plan::Campfire => "campfire",
        Plan::Building(kind) => match kind {
            BuildingKind::Hut { .. } => "hut",
            BuildingKind::DrumTower => "drum-tower",
            BuildingKind::WarriorTraining => "warrior-hut",
            BuildingKind::Temple => "temple",
            BuildingKind::SpyTraining => "spy-hut",
            BuildingKind::FirewarriorTraining => "firewarrior-hut",
            BuildingKind::BoatHut => "boat-hut",
            BuildingKind::AirshipHut => "airship-hut",
            _ => return None,
        },
    };
    Some(format!("icons/buildings/{name}.png"))
}

/// The "?" of plans to discover (`hfx0-0.dat`), drawn alone.
pub const UNKNOWN_ICON: usize = 1055;

/// A tile's picture (sprite indices in `hfx0-0.dat`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileIcon {
    /// Available: `idle`, `hovered` while hovered or pressed.
    Building { idle: usize, hovered: usize },
    /// To discover: the "?" (`UNKNOWN_ICON`) alone.
    Unknown,
}

/// A tile of the tab: a building of the book, the camp fire, or an empty cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tile {
    Slot(BuildSlot),
    Campfire,
    Empty,
}

impl Tile {
    /// What a click on it picks, if it can be picked.
    pub fn plan(&self) -> Option<Plan> {
        match self {
            Tile::Slot(s) if s.availability == BuildAvailability::Available => {
                Some(Plan::Building(s.kind))
            }
            Tile::Campfire => Some(Plan::Campfire),
            _ => None,
        }
    }

    /// Where a Shift click sends the selection (`GameMap::send_into`): nowhere for a building still to discover.
    pub fn destination(&self) -> Option<Destination> {
        match self {
            Tile::Slot(s) if s.availability == BuildAvailability::Discoverable => None,
            Tile::Slot(s) => Some(Destination::Kind(s.kind)),
            Tile::Campfire => Some(Destination::Campfire),
            Tile::Empty => None,
        }
    }

    pub fn view(&self) -> BuildTileView {
        match self {
            Tile::Slot(s) => build_tile_view(s),
            Tile::Campfire => BuildTileView {
                label: "Camp fire",
                shown: true,
                unknown: false,
            },
            Tile::Empty => BuildTileView {
                label: "",
                shown: false,
                unknown: false,
            },
        }
    }

    /// Its pictures on the panel (`hfx0-0.dat`, as the original's: rev/ui.md "Build panel building
    /// buttons"). None for an empty or hidden cell.
    pub fn icon(&self) -> Option<TileIcon> {
        if self.view().unknown {
            return Some(TileIcon::Unknown);
        }
        let k = self.picture()?;
        self.plan()?;
        Some(TileIcon::Building {
            idle: PICTURES + k,
            hovered: HOVERED_PICTURES + k,
        })
    }

    /// Its building's place k in the pictures' order (the cursor's: `virtual_cursor::plan_sprite`), whatever its
    /// availability; None for an empty cell.
    pub fn picture(&self) -> Option<usize> {
        let plan = match self {
            Tile::Slot(s) => Plan::Building(s.kind),
            Tile::Campfire => Plan::Campfire,
            Tile::Empty => return None,
        };
        Some(
            crate::virtual_cursor::plan_sprite(plan)?
                - *pop3_format::sprites::POINTER_BUILDING_ICONS.start(),
        )
    }

    pub fn describe(&self) -> String {
        const USE: &str =
            "Right click: look at your next one. Shift+click with people selected: send them in.";
        match self {
            Tile::Slot(s) => describe_build(s),
            Tile::Campfire => format!(
                "Camp fire\nLit at once, no wood, on flat free ground; left alone, it goes out. {USE}"
            ),
            Tile::Empty => String::new(),
        }
    }
}

/// The tab's tiles in `LAYOUT` order: the book's buildings, the camp fire, the empty cell.
pub fn tiles(book: &BuildBook) -> Vec<Tile> {
    LAYOUT
        .iter()
        .flatten()
        .map(|cell| match *cell {
            Cell::Building(kind) => book.slot(kind).map_or(Tile::Empty, |s| Tile::Slot(*s)),
            Cell::Campfire => Tile::Campfire,
            Cell::Empty => Tile::Empty,
        })
        .collect()
}

/// What a tile shows: its label, whether it is drawn as a tile at all and whether it is "?".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildTileView {
    pub label: &'static str,
    pub shown: bool,
    pub unknown: bool,
}

pub fn panel_name(kind: BuildingKind) -> &'static str {
    match kind {
        BuildingKind::Hut { .. } => "Hut",
        BuildingKind::DrumTower => "Drum tower",
        BuildingKind::Temple => "Temple",
        BuildingKind::SpyTraining => "Spy hut",
        BuildingKind::WarriorTraining => "Warrior hut",
        BuildingKind::FirewarriorTraining => "Fire-warrior hut",
        BuildingKind::BoatHut => "Boat hut",
        BuildingKind::AirshipHut => "Airship hut",
        _ => "Building",
    }
}

pub fn build_tile_view(slot: &BuildSlot) -> BuildTileView {
    match slot.availability {
        BuildAvailability::Hidden => BuildTileView {
            label: "",
            shown: false,
            unknown: false,
        },
        BuildAvailability::Discoverable => BuildTileView {
            label: "?",
            shown: true,
            unknown: true,
        },
        BuildAvailability::Available => BuildTileView {
            label: panel_name(slot.kind),
            shown: true,
            unknown: false,
        },
    }
}

pub fn describe_build(slot: &BuildSlot) -> String {
    match slot.availability {
        BuildAvailability::Hidden | BuildAvailability::Discoverable => String::new(),
        BuildAvailability::Available => format!(
            "{}\nClick to place it: Space turns it, right click on the map puts it away. Right click: look at your next one. Shift+click with people selected: send them in.",
            panel_name(slot.kind)
        ),
    }
}

/// The player's buildings on `map` (`GameMap::build_books`).
pub fn player_builds(map: &GameMap) -> &BuildBook {
    &map.tribe_state[crate::units::PLAYER as usize].buildings
}

/// The player's tab on this map: `tiles` of their book, with no camp fire in the tutorial (ui-and-editor.md
/// "Tutorial": the original's guard post).
pub fn player_tiles(map: &GameMap) -> Vec<Tile> {
    let mut all = tiles(player_builds(map));
    if map.tutorial {
        for t in all.iter_mut().filter(|t| **t == Tile::Campfire) {
            *t = Tile::Empty;
        }
    }
    all
}

/// Where the player's things a tile stands for are (built buildings of its kind, camp fires), world units, in id
/// order: what right clicks on it look at, one after the other.
pub fn own_places(map: &GameMap, tile: &Tile) -> Vec<(u16, u16)> {
    let player = crate::units::PLAYER;
    match tile.destination() {
        Some(Destination::Kind(kind)) => map
            .buildings
            .iter()
            .filter(|b| {
                b.owner == player
                    && b.stage() == game_core::building::Stage::Built
                    && game_core::send_in::same_kind(b.kind, kind)
            })
            .map(|b| b.centre())
            .collect(),
        Some(Destination::Campfire) => map
            .campfires
            .iter()
            .filter(|f| f.owner == player)
            .map(|f| f.centre())
            .collect(),
        None => Vec::new(),
    }
}

/// The next of `count` places to look at after `last` (the tile last clicked and its step), for tile `tile`.
pub fn next_step(last: Option<(usize, usize)>, tile: usize, count: usize) -> Option<usize> {
    (count > 0).then(|| match last {
        Some((t, step)) if t == tile => (step + 1) % count,
        _ => 0,
    })
}

#[derive(Component)]
pub(super) struct BuildTile(pub usize);
#[derive(Component)]
struct BuildLabel(usize);
#[derive(Component)]
struct BuildIcon(usize);
#[derive(Component)]
struct BuildInfo;

/// Each cell's picture of `LAYOUT` without the original files (`generated_picture_asset`), loaded once; empty with
/// them.
#[derive(Resource, Default)]
struct GeneratedPictures(Vec<Option<Handle<Image>>>);

fn load_generated_pictures(
    levels: Res<LevelList>,
    assets: Res<AssetServer>,
    mut pictures: ResMut<GeneratedPictures>,
) {
    if levels.original {
        return;
    }
    pictures.0 = LAYOUT
        .iter()
        .flatten()
        .map(|cell| {
            let plan = match *cell {
                Cell::Building(kind) => Plan::Building(kind),
                Cell::Campfire => Plan::Campfire,
                Cell::Empty => return None,
            };
            Some(assets.load(generated_picture_asset(plan)?))
        })
        .collect();
}

pub struct BuildPlugin;

/// The tab's index in `panel::TABS`.
pub const BUILD_TAB: usize = 1;

/// Where each building's tile is on screen (`discovery_building`).
#[derive(bevy::ecs::system::SystemParam)]
pub struct BuildTiles<'w, 's> {
    tiles: Query<
        'w,
        's,
        (
            &'static BuildTile,
            &'static UiGlobalTransform,
            &'static ComputedNode,
        ),
    >,
}

impl BuildTiles<'_, '_> {
    /// The centre of `kind`'s tile (any hut: the hut's), logical pixels, once laid out.
    pub fn centre(&self, kind: BuildingKind) -> Option<Vec2> {
        let same = |c: &Cell| {
            matches!(
                (c, kind),
                (
                    Cell::Building(BuildingKind::Hut { .. }),
                    BuildingKind::Hut { .. }
                )
            ) || *c == Cell::Building(kind)
        };
        let i = LAYOUT.iter().flatten().position(same)?;
        let (_, at, node) = self
            .tiles
            .iter()
            .find(|(t, _, n)| t.0 == i && n.size() != Vec2::ZERO)?;
        Some(at.translation * node.inverse_scale_factor())
    }
}

impl Plugin for BuildPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GeneratedPictures>()
            .add_systems(Startup, (spawn_tab, load_generated_pictures))
            .add_systems(
                Update,
                (
                    (tile_clicks, look_at_next).in_set(crate::menu::Gameplay),
                    update_tiles,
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
) {
    let Some((entity, _)) = tabs.iter().find(|(_, t)| t.0 == BUILD_TAB) else {
        return;
    };
    if *look == super::PanelLook::Original {
        commands
            .entity(entity)
            .with_children(super::original_build::spawn);
        return;
    }
    commands.entity(entity).with_children(|c| {
        c.spawn(Node {
            display: Display::Grid,
            grid_template_columns: RepeatedGridTrack::flex(2, 1.0),
            row_gap: px(4),
            column_gap: px(4),
            ..default()
        })
        .with_children(|grid| {
            for i in 0..LAYOUT.len() * 2 {
                grid.spawn((
                    BuildTile(i),
                    crate::ui_button::button(),
                    Node {
                        height: px(58),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        padding: UiRect::all(px(3)),
                        border: UiRect::all(px(2)),
                        ..default()
                    },
                    BackgroundColor(Color::NONE),
                    BorderColor::all(Color::NONE),
                ))
                .with_children(|tile| {
                    tile.spawn((
                        BuildIcon(i),
                        ImageNode::default(),
                        Node {
                            display: Display::None,
                            height: px(46),
                            ..default()
                        },
                    ));
                    tile.spawn((
                        BuildLabel(i),
                        Text::new(""),
                        TextFont {
                            font_size: FontSize::Px(12.0),
                            ..default()
                        },
                        TextColor(INK),
                        TextLayout::justify(Justify::Center),
                    ));
                });
            }
        });
        c.spawn((
            BuildInfo,
            Text::new(""),
            TextFont {
                font_size: FontSize::Px(12.0),
                ..default()
            },
            TextColor(INK),
            Node {
                min_height: px(48),
                ..default()
            },
        ));
    });
}

/// A left click on an available building or the camp fire picks it as the blueprint (and puts any spell away); with
/// people selected and Shift held, sends them in instead (`GameMap::send_into`).
fn tile_clicks(
    q: Query<(&Interaction, &BuildTile), Changed<Interaction>>,
    map: Res<CurrentMap>,
    keys: crate::keymap::Shortcuts,
    selection: Res<crate::units::selection::Selection>,
    mut schedule: ResMut<crate::units::GameSchedule>,
    mut blueprint: ResMut<crate::blueprint::Blueprint>,
    mut spell: ResMut<crate::hud::spells::SelectedSpell>,
    mut sounds: MessageWriter<PlaySound>,
) {
    let tiles = player_tiles(&map.0);
    for (interaction, tile) in &q {
        let Some(t) = tiles
            .get(tile.0)
            .filter(|_| *interaction == Interaction::Pressed)
        else {
            continue;
        };
        if keys.mods().shift && !selection.units.is_empty() {
            for c in t.destination().map_or(Vec::new(), |to| {
                map.0.send_into(crate::units::PLAYER, &selection.units, to)
            }) {
                schedule.issue(c);
            }
        } else if let Some(plan) = t.plan() {
            blueprint.pick(plan);
            spell.0 = None;
            sounds.write(PlaySound::flat(SoundCue::BuildButton));
        }
    }
}

/// A right click on a tile flies the camera to the player's next building of its kind (or camp fire), one after the
/// other at each click.
fn look_at_next(
    mouse: Res<ButtonInput<MouseButton>>,
    q: Query<(&Interaction, &BuildTile)>,
    map: Res<CurrentMap>,
    mut rig: ResMut<crate::camera::CameraRig>,
    mut last: Local<Option<(usize, usize)>>,
) {
    if !mouse.just_pressed(MouseButton::Right) {
        return;
    }
    let Some((_, tile)) = q.iter().find(|(i, _)| **i != Interaction::None) else {
        return;
    };
    let all = player_tiles(&map.0);
    let Some(t) = all.get(tile.0) else { return };
    let places = own_places(&map.0, t);
    let Some(step) = next_step(*last, tile.0, places.len()) else {
        return;
    };
    *last = Some((tile.0, step));
    let (x, z) = places[step];
    rig.fly_to(Vec2::new(x as f32, z as f32) / pop3_format::WORLD_UNITS_PER_CELL as f32);
}

fn update_tiles(
    map: Res<CurrentMap>,
    blueprint: Res<crate::blueprint::Blueprint>,
    (mut icons, mut images, generated): (
        ResMut<crate::tooltip::IconImages>,
        ResMut<Assets<Image>>,
        Res<GeneratedPictures>,
    ),
    mut tiles: Query<
        (
            &BuildTile,
            &Interaction,
            &mut BackgroundColor,
            &mut BorderColor,
        ),
        Without<super::original_panel::Framed>,
    >,
    mut labels: Query<(&BuildLabel, &mut Text, &mut TextFont, &mut Node), Without<BuildIcon>>,
    mut pictures: Query<(&BuildIcon, &mut ImageNode, &mut Node), Without<BuildLabel>>,
) {
    let all = self::tiles(player_builds(&map.0));
    let views: Vec<BuildTileView> = all.iter().map(Tile::view).collect();
    let hovered: Vec<usize> = tiles
        .iter()
        .filter(|(_, i, ..)| **i != Interaction::None)
        .map(|(t, ..)| t.0)
        .collect();
    // What each tile draws: its picture (the bright one while hovered) or the "?" alone, untinted. Without the
    // original files, our own picture in black; for a "?", nothing: the label instead.
    let mut drawn: Vec<Option<(Handle<Image>, Color)>> = Vec::new();
    for (i, tile) in all.iter().enumerate() {
        let mut sprite = |index: usize| {
            icons
                .sprite(index, &mut images)
                .map(|s| (s.0, Color::WHITE))
        };
        drawn.push(match tile.icon() {
            Some(TileIcon::Building {
                idle,
                hovered: bright,
            }) => sprite(if hovered.contains(&i) { bright } else { idle }).or_else(|| {
                let picture = generated.0.get(i)?.clone()?;
                Some((picture, ICON_ON_PANEL))
            }),
            Some(TileIcon::Unknown) => sprite(UNKNOWN_ICON),
            None => None,
        });
    }
    for (tile, interaction, mut bg, mut border) in &mut tiles {
        let Some(v) = views.get(tile.0) else { continue };
        let (fill, edge) = match (v.shown, v.unknown) {
            (false, _) => (Color::srgba(0.0, 0.0, 0.0, 0.10), Color::NONE),
            (true, true) => (Color::srgb(0.36, 0.24, 0.10), DARK_BROWN),
            (true, false) => (super::panel::PARCHMENT, DARK_BROWN),
        };
        bg.set_if_neq(BackgroundColor(fill));
        let picked =
            blueprint.plan.is_some() && blueprint.plan == all.get(tile.0).and_then(Tile::plan);
        border.set_if_neq(BorderColor::all(
            match (picked, v.shown && *interaction == Interaction::Hovered) {
                (true, _) => Color::WHITE,
                (_, true) if !v.unknown => Color::srgb(1.0, 0.95, 0.7),
                _ => edge,
            },
        ));
    }
    let show = |node: &mut Node, shown: bool| {
        let display = if shown { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
    };
    for (pic, mut image, mut node) in &mut pictures {
        let d = drawn.get(pic.0).cloned().flatten();
        show(&mut node, d.is_some());
        if let Some((h, ink)) = d.filter(|(h, ink)| image.image != *h || image.color != *ink) {
            (image.image, image.color) = (h, ink);
        }
    }
    for (label, mut text, mut font, mut node) in &mut labels {
        let Some(v) = views.get(label.0) else {
            continue;
        };
        show(&mut node, drawn.get(label.0).is_none_or(|d| d.is_none()));
        if text.0 != v.label {
            text.0 = v.label.to_string();
        }
        font.font_size = FontSize::Px(if v.unknown { 22.0 } else { 11.0 });
    }
}

fn update_info(
    map: Res<CurrentMap>,
    tiles: Query<(&BuildTile, &Interaction)>,
    mut info: Query<&mut Text, With<BuildInfo>>,
) {
    let all = self::tiles(player_builds(&map.0));
    let hovered = tiles
        .iter()
        .find(|(_, i)| **i == Interaction::Hovered)
        .and_then(|(t, _)| all.get(t.0));
    let text = hovered
        .map(Tile::describe)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Hover a building to see it.".into());
    for mut t in &mut info {
        if t.0 != text {
            t.0.clone_from(&text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot(kind: BuildingKind, availability: BuildAvailability) -> BuildSlot {
        BuildSlot { kind, availability }
    }

    #[test]
    fn the_tutorial_has_no_camp_fire_tile() {
        let mut map = GameMap::sandbox_buildings();
        assert!(player_tiles(&map).contains(&Tile::Campfire));
        map.tutorial = true;
        assert!(!player_tiles(&map).contains(&Tile::Campfire));
    }

    #[test]
    fn tiles_per_state() {
        assert!(!build_tile_view(&slot(BuildingKind::Temple, BuildAvailability::Hidden)).shown);
        let unknown = build_tile_view(&slot(BuildingKind::Temple, BuildAvailability::Discoverable));
        assert_eq!((unknown.label, unknown.unknown), ("?", true));
        assert_eq!(
            build_tile_view(&slot(
                BuildingKind::Hut { size: 1 },
                BuildAvailability::Available
            ))
            .label,
            "Hut"
        );
        assert!(
            describe_build(&slot(BuildingKind::BoatHut, BuildAvailability::Available))
                .starts_with("Boat hut")
        );
        assert!(
            describe_build(&slot(
                BuildingKind::BoatHut,
                BuildAvailability::Discoverable
            ))
            .is_empty(),
            "a \"?\" says nothing"
        );
    }

    #[test]
    fn the_original_grid_two_by_five() {
        let all = tiles(&BuildBook::all(BuildAvailability::Available));
        assert_eq!(all.len(), 10);
        let kinds: Vec<Option<BuildingKind>> = all
            .iter()
            .map(|t| match t {
                Tile::Slot(s) => Some(s.kind),
                _ => None,
            })
            .collect();
        assert_eq!(
            kinds[..8],
            [
                Some(BuildingKind::Hut { size: 1 }),
                Some(BuildingKind::DrumTower),
                Some(BuildingKind::WarriorTraining),
                Some(BuildingKind::Temple),
                Some(BuildingKind::SpyTraining),
                Some(BuildingKind::FirewarriorTraining),
                Some(BuildingKind::BoatHut),
                Some(BuildingKind::AirshipHut)
            ]
        );
        assert_eq!(all[8..], [Tile::Campfire, Tile::Empty]);
        assert_eq!(
            (Tile::Campfire.plan(), Tile::Empty.plan()),
            (Some(Plan::Campfire), None)
        );
        assert_eq!(Tile::Empty.destination(), None);
        assert_eq!(
            Tile::Slot(slot(BuildingKind::Temple, BuildAvailability::Discoverable)).destination(),
            None,
            "a \"?\" does nothing"
        );
        assert_eq!(
            all[0].icon(),
            Some(TileIcon::Building {
                idle: 1028,
                hovered: 1046
            }),
            "the hut's"
        );
        assert_eq!(
            all[3].icon(),
            Some(TileIcon::Building {
                idle: 1032,
                hovered: 1050
            }),
            "the temple's, in the cursor's order"
        );
        assert_eq!(
            all[5].icon(),
            Some(TileIcon::Building {
                idle: 1031,
                hovered: 1049
            }),
            "the firewarrior hut's"
        );
        assert_eq!(
            Tile::Campfire.icon(),
            Some(TileIcon::Building {
                idle: 1036,
                hovered: 1054
            }),
            "the camp fire's, last"
        );
        assert_eq!(
            Tile::Slot(slot(
                BuildingKind::Hut { size: 3 },
                BuildAvailability::Available
            ))
            .icon(),
            all[0].icon(),
            "any hut"
        );
        assert_eq!(Tile::Empty.icon(), None);
        assert_eq!(
            Tile::Slot(slot(BuildingKind::Temple, BuildAvailability::Hidden)).icon(),
            None
        );
        assert_eq!(
            Tile::Slot(slot(BuildingKind::Temple, BuildAvailability::Discoverable)).icon(),
            Some(TileIcon::Unknown),
            "the \"?\" alone"
        );
    }

    #[test]
    fn every_tile_has_its_own_generated_picture() {
        let plans: Vec<Plan> = tiles(&BuildBook::all(BuildAvailability::Available))
            .iter()
            .filter_map(Tile::plan)
            .collect();
        let files: std::collections::BTreeSet<String> = plans
            .iter()
            .filter_map(|&p| generated_picture_asset(p))
            .collect();
        assert_eq!(files.len(), plans.len(), "no two tiles share one");
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        for file in files {
            assert!(assets.join(&file).is_file(), "{file}");
        }
        assert_eq!(
            generated_picture_asset(Plan::Building(BuildingKind::Vault)),
            None
        );
    }

    #[test]
    fn right_clicks_go_round_the_players_buildings_of_a_kind() {
        assert_eq!(next_step(None, 3, 2), Some(0));
        assert_eq!(next_step(Some((3, 0)), 3, 2), Some(1));
        assert_eq!(next_step(Some((3, 1)), 3, 2), Some(0), "back to the first");
        assert_eq!(
            next_step(Some((3, 1)), 4, 2),
            Some(0),
            "another tile starts over"
        );
        assert_eq!(next_step(None, 3, 0), None, "none of them");
        let map = GameMap::sandbox_buildings();
        let huts = own_places(
            &map,
            &Tile::Slot(slot(
                BuildingKind::Hut { size: 1 },
                BuildAvailability::Available,
            )),
        );
        assert!(huts.len() > 1, "every hut size");
        assert_eq!(own_places(&map, &Tile::Campfire).len(), 1);
    }
}
