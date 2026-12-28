//! Reincarnation sites: a stone ring around the shaman's spawn point. Every stone is its own
//! `Grounded` part, so the ring follows slopes and the planet curve instead of staying flat.
//! With the original files the stones are the game's reincarnation stones in the tribe's colour,
//! textured from the level theme's atlas; otherwise (or with `--no-original`) plain generated
//! blocks tinted with the tribe colour.

use crate::camera::CameraRig;
use crate::game_frame::GameYaw;
use crate::grounded::Grounded;
use crate::original_models::{OriginalObjects, atlas_image, object_mesh, to_mesh};
use crate::sim_time::SimNow;
use crate::units::PLAYER;
use crate::world::{CurrentMap, LevelList};
use bevy::prelude::*;
use bevy::render::render_resource::Face;
use game_core::map::GameMap;
use game_core::site::ReincarnationSite;
pub use game_core::site::SLOTS;
use game_core::tribes::TribeId;
use game_core::unit::Action;
use pop3_format::catalog::REINCARNATION_STONE;
use pop3_format::{Atlas, Object, Theme, WORLD_UNITS_PER_CELL};

const STONE: Vec3 = Vec3::new(0.22, 0.6, 0.22);
/// Footprint half size of a ring stone, wide enough for the original pillar (~0.47 cell).
const STONE_HALF: f32 = 0.24;
/// Theme whose atlas textures the stones on maps without one (sandboxes, generated maps).
const DEFAULT_THEME: u8 = 0;
/// How far below its resting height a pillar not built yet waits, hidden (the original has no pillar then): deep
/// enough to clear the original `REINCARNATION_STONE` mesh (0 to 400 world units, 0.78 cells, origin at its base)
/// and the generated block alike.
const HIDDEN_DEPTH: f32 = 1.2;
/// A new pillar starts 256 world units (half a cell) below the ground and climbs 16 a turn, that first turn
/// included, for `RISE_TURNS` turns (rev/worship.md "Pillars": first seen at ground - 240); a gone-out
/// tribe's pillars go down 8 a turn for `SINK_TURNS` turns, then are gone (same section).
const RISE_DEPTH: f32 = 256.0 / 512.0;
const RISE_TURNS: f32 = 16.0;
const SINK_TURNS: f32 = 32.0;
const SINK_EVERY: f32 = 8.0;

/// Whether a site's stones are drawn: enabled, or sinking since its tribe went out.
fn site_drawn(site: &ReincarnationSite) -> bool {
    site.enabled || site.sunk.is_some()
}

#[derive(Component)]
struct SiteMarker;

/// A pillar mesh's own slot, for `rise_site_pillars` to pose it from the model (`ReincarnationSite::pillar_built`)
/// independently of the others: `lift` is the resting height set at spawn (0 for an original mesh, half the
/// generated block's own height).
#[derive(Component, Clone, Copy)]
struct SitePillar {
    owner: TribeId,
    slot: u8,
    lift: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SitePart {
    pub ground: Grounded,
    pub yaw: GameYaw,
}

pub struct SitesPlugin;

impl Plugin for SitesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                respawn_markers,
                rise_site_pillars.after(crate::units::run_ticks),
            ),
        )
        .add_systems(Update, look_at_site.in_set(crate::menu::Gameplay));
    }
}

/// Where the player's reincarnation site is (cells), if the map has one.
pub fn player_site_cell(map: &GameMap) -> Option<Vec2> {
    map.site_of(PLAYER).map(site_cell_pos)
}

/// Whether the player's own shaman is mid build/rebuild ritual (`game_core::unit::Action::BuildingSite`,
/// rev/worship.md "Build/rebuild ritual").
fn player_shaman_building(map: &GameMap) -> bool {
    map.units.iter().any(|u| {
        u.owner == game_core::tribes::Owner::Tribe(PLAYER)
            && matches!(u.action, Action::BuildingSite(_))
    })
}

/// One of the four cases `input_lock::input_locked` composes for every manual-input system.
pub fn site_build_active(map: Res<CurrentMap>) -> bool {
    player_shaman_building(&map.0)
}

/// H flies the camera to the player's reincarnation site.
fn look_at_site(keys: crate::keymap::Shortcuts, mut rig: ResMut<CameraRig>, map: Res<CurrentMap>) {
    if keys.just_pressed(crate::keymap::Shortcut::LookAtSite)
        && let Some(cell) = player_site_cell(&map.0)
    {
        rig.fly_to(cell);
    }
}

/// Original tribe colours: blue, red, yellow, green; grey for `Owner::Wild` (a wildman, or any other
/// non-tribe owner).
pub fn tribe_color(owner: impl Into<game_core::tribes::Owner>) -> Color {
    use game_core::tribes::{Owner, TribeId};
    match owner.into() {
        Owner::Tribe(TribeId::Blue) => Color::srgb(0.15, 0.35, 0.95),
        Owner::Tribe(TribeId::Red) => Color::srgb(0.9, 0.15, 0.1),
        Owner::Tribe(TribeId::Yellow) => Color::srgb(0.95, 0.85, 0.15),
        Owner::Tribe(TribeId::Green) => Color::srgb(0.2, 0.75, 0.2),
        Owner::Wild => Color::srgb(0.6, 0.6, 0.6),
    }
}

/// Site centre in cell coordinates (floats are fine outside the simulation).
pub fn site_cell_pos(site: &ReincarnationSite) -> Vec2 {
    Vec2::new(site.x as f32, site.z as f32) / WORLD_UNITS_PER_CELL as f32
}

/// Turn (game frame) bringing the stone's front (-Z in its own game frame: the glyph side, which it also
/// leans towards) to the centre, for a stone standing at offset `(dx, dz)` from it: the original's slot angles
/// (slot × 256 of 2048).
pub fn face_centre(dx: f32, dz: f32) -> GameYaw {
    GameYaw(dx.atan2(dz))
}

/// A pillar on each slot, on its cell's centre, facing the centre (where the shaman stands).
pub fn site_parts(site: &ReincarnationSite) -> Vec<SitePart> {
    let centre = site_cell_pos(site);
    SLOTS
        .iter()
        .map(|&(dx, dz)| {
            let (dx, dz) = (dx as f32, dz as f32);
            SitePart {
                ground: Grounded {
                    at: centre + Vec2::new(dx, dz),
                    half: STONE_HALF,
                },
                yaw: face_centre(dx, dz),
            }
        })
        .collect()
}

/// Original stone and its theme atlas, None without original files.
fn original_stone<'a>(
    levels: &LevelList,
    objects: &'a OriginalObjects,
    theme: u8,
) -> Option<(&'a Object, Image)> {
    if !levels.original_art {
        return None;
    }
    let stone = objects.0.as_ref()?.get(REINCARNATION_STONE)?;
    let load = || -> Result<_, pop3_format::LevelError> {
        Ok((
            Atlas::load(&levels.data_dir, theme)?,
            Theme::load(&levels.data_dir, theme)?,
        ))
    };
    let (atlas, palette) = load()
        .map_err(|e| warn!("object atlas for theme {theme}: {e}"))
        .ok()?;
    Some((stone, atlas_image(&atlas, &palette.palette)))
}

/// What the site stones are drawn from, besides the map's theme: each enabled site's tribe and place (its pillars'
/// rise is `rise_site_pillars`'s).
pub fn site_layout(map: &GameMap) -> Vec<(TribeId, u16, u16)> {
    map.sites
        .iter()
        .filter(|s| site_drawn(s))
        .map(|s| (s.owner, s.x, s.z))
        .collect()
}

type SitesDrawn = (u32, bool, Option<u8>, Vec<(TribeId, u16, u16)>);

/// The stones of every enabled site, drawn again only when the sites' layout changes (`site_layout`, a new map).
#[allow(clippy::too_many_arguments)]
fn respawn_markers(
    mut commands: Commands,
    map: Res<CurrentMap>,
    now: Res<SimNow>,
    levels: Res<LevelList>,
    objects: Res<OriginalObjects>,
    existing: Query<Entity, With<SiteMarker>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    clock: Res<crate::units::SimClock>,
    mut drawn: Local<Option<SitesDrawn>>,
) {
    if !map.is_changed() {
        return;
    }
    let key = (
        clock.game,
        levels.original_art,
        map.0.theme,
        site_layout(&map.0),
    );
    if !crate::views::layout_changed(&mut drawn, key) {
        return;
    }
    for e in &existing {
        commands.entity(e).despawn();
    }
    let original = original_stone(&levels, &objects, map.0.theme.unwrap_or(DEFAULT_THEME)).map(
        |(stone, image)| {
            let mat = StandardMaterial {
                base_color_texture: Some(images.add(image)),
                perceptual_roughness: 0.95,
                cull_mode: Some(Face::Back),
                ..default()
            };
            (stone, mats.add(mat))
        },
    );
    let block_mesh = meshes.add(Cuboid::from_size(STONE));
    for site in map.0.sites.iter().filter(|s| site_drawn(s)) {
        let (mesh, mat, lift) = match &original {
            Some((obj, mat)) => (
                meshes.add(to_mesh(object_mesh(obj, site.owner))),
                mat.clone(),
                0.0,
            ),
            None => {
                let tint = Color::srgb(0.55, 0.52, 0.48).mix(&tribe_color(site.owner), 0.35);
                (
                    block_mesh.clone(),
                    mats.add(StandardMaterial {
                        base_color: tint,
                        perceptual_roughness: 0.9,
                        ..default()
                    }),
                    STONE.y / 2.0,
                )
            }
        };
        for (slot, part) in site_parts(site).into_iter().enumerate() {
            // Starts posed at its own current `pillar_height`, not blindly at `lift`: spawning here always
            // visible-at-rest for one frame (before `rise_site_pillars` next corrects it) would flash every
            // not-yet-built pillar fully into view the instant a level loads.
            let y = pillar_height(site, slot as u8, lift, *now);
            commands
                .spawn((
                    SiteMarker,
                    crate::object_scale::Scaled(crate::object_scale::ObjectGroup::Scenery),
                    part.ground,
                    Transform::from_rotation(part.yaw.into()),
                    Visibility::Hidden,
                ))
                .with_child((
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(mat.clone()),
                    Transform::from_xyz(0.0, y, 0.0),
                    SitePillar {
                        owner: site.owner,
                        slot: slot as u8,
                        lift,
                    },
                ));
        }
    }
}

/// A pillar's own local Y at `now`: its resting `lift` once built, `HIDDEN_DEPTH` below it before its own shot has
/// landed (`ReincarnationSite::pillar_built`, "Build/rebuild ritual"); from its build turn it climbs from
/// `RISE_DEPTH` below a sixteenth at a time, at once on its first turn, to `lift` after `RISE_TURNS`. A non-animated
/// site's pillars stand at `lift` at once, skipping the rise rather than playing it from tick zero at map load.
/// Sinking (its tribe gone out), one more pillar every `SINK_EVERY` turns, from the last slot, goes down `RISE_DEPTH`
/// over `SINK_TURNS`, then is hidden.
fn pillar_height(site: &ReincarnationSite, slot: u8, lift: f32, now: SimNow) -> f32 {
    let turns = |since| now.secs_since(since) / crate::sim_time::TICK_SECS;
    let hidden = lift - HIDDEN_DEPTH;
    let built = if site.animated {
        site.pillar_built(slot)
    } else {
        Some(game_core::time::Tick::ZERO)
    };
    let standing = match built {
        None => return hidden,
        Some(_) if !site.animated => lift,
        Some(at) => lift - RISE_DEPTH * (1.0 - ((turns(at) + 1.0) / RISE_TURNS).clamp(0.0, 1.0)),
    };
    let Some(sunk) = site.sunk else {
        return standing;
    };
    let last = game_core::site::SLOTS.len() as u8 - 1;
    let sinking = turns(sunk) - SINK_EVERY * last.saturating_sub(slot) as f32;
    if sinking >= SINK_TURNS {
        return hidden;
    }
    standing.min(lift - RISE_DEPTH * (sinking / SINK_TURNS).clamp(0.0, 1.0))
}

/// Poses each pillar mesh at `pillar_height`, every frame.
fn rise_site_pillars(
    map: Res<CurrentMap>,
    now: Res<SimNow>,
    mut pillars: Query<(&SitePillar, &mut Transform)>,
) {
    for (p, mut t) in &mut pillars {
        if let Some(site) = map.0.sites.iter().find(|s| s.owner == p.owner) {
            t.translation.y = pillar_height(site, p.slot, p.lift, *now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn h_finds_the_players_site_if_any() {
        let mut map = GameMap::sandbox_walk();
        assert_eq!(player_site_cell(&map), Some(Vec2::new(64.5, 64.5)));
        map.sites.clear();
        assert_eq!(player_site_cell(&map), None, "no site: the camera stays");
    }

    #[test]
    fn levelling_the_ground_keeps_the_site_layout() {
        let mut map = GameMap::sandbox_walk();
        let before = site_layout(&map);
        assert!(!before.is_empty());
        map.terrain.set(64, 64, map.terrain.get(64, 64) + 50);
        assert_eq!(site_layout(&map), before);
        map.sites[0].enabled = false;
        assert_ne!(site_layout(&map), before, "a site turned off");
    }

    #[test]
    fn site_centre_is_cell_centre() {
        let s = ReincarnationSite::at_cell(game_core::tribes::TribeId::Blue, (8, 107), 0);
        assert_eq!(site_cell_pos(&s), Vec2::new(8.5, 107.5));
    }

    #[test]
    fn stones_face_the_centre() {
        let s = ReincarnationSite::at_cell(game_core::tribes::TribeId::Blue, (10, 20), 0);
        let centre = site_cell_pos(&s);
        for p in &site_parts(&s) {
            let front = Quat::from_rotation_y(p.yaw.0) * Vec3::NEG_Z;
            let to_centre = (centre - p.ground.at).normalize();
            assert!(
                front.xz().distance(to_centre) < 1e-5,
                "{front:?} vs {to_centre:?}"
            );
        }
    }

    #[test]
    fn a_gone_out_tribes_pillars_sink_one_after_the_other() {
        let mut site = ReincarnationSite::at_cell(game_core::tribes::TribeId::Blue, (10, 10), 0);
        site.enabled = false;
        site.sunk = Some(game_core::time::Tick::from_wire(12));
        let at = |n: u32| SimNow {
            tick: game_core::time::Tick::from_wire(n),
            frac: 0.0,
        };
        assert!(site_drawn(&site));
        let height = |slot: u8, n: u32| pillar_height(&site, slot, 0.3, at(12 + n));
        assert_eq!(height(7, 0), 0.3);
        assert!((height(7, 16) - (0.3 - RISE_DEPTH / 2.0)).abs() < 0.01);
        assert_eq!(height(7, 32), 0.3 - HIDDEN_DEPTH, "gone");
        assert!((height(0, 56) - 0.3).abs() < 1e-4, "the last to go");
        assert_eq!(height(0, 88), 0.3 - HIDDEN_DEPTH, "gone after 88 turns");
    }

    #[test]
    fn a_non_animated_sites_pillar_always_stands_at_its_resting_height() {
        let site = ReincarnationSite::at_cell(game_core::tribes::TribeId::Blue, (10, 10), 0);
        let now = SimNow {
            tick: game_core::time::Tick::ZERO,
            frac: 0.0,
        };
        assert_eq!(pillar_height(&site, 3, 0.3, now), 0.3);
    }

    #[test]
    fn an_animated_sites_pillar_is_hidden_until_built_then_climbs_16_turns_to_its_resting_height() {
        let mut site = ReincarnationSite {
            animated: true,
            ..ReincarnationSite::at_cell(game_core::tribes::TribeId::Blue, (10, 10), 0)
        };
        let at = |n: u32| SimNow {
            tick: game_core::time::Tick::from_wire(n),
            frac: 0.0,
        };
        assert_eq!(
            pillar_height(&site, 3, 0.3, at(0)),
            0.3 - HIDDEN_DEPTH,
            "not built yet: hidden"
        );
        site.pillars[3] = Some(game_core::time::Tick::from_wire(10));
        let close = |a: f32, b: f32| (a - b).abs() < 1e-4;
        assert!(
            close(pillar_height(&site, 3, 0.3, at(10)), 0.3 - 240.0 / 512.0),
            "its first turn already climbed 16 of the 256"
        );
        assert!(close(
            pillar_height(&site, 3, 0.3, at(17)),
            0.3 - 128.0 / 512.0
        ));
        assert_eq!(
            pillar_height(&site, 3, 0.3, at(25)),
            0.3,
            "up after 16 turns"
        );
        assert_eq!(
            pillar_height(&site, 2, 0.3, at(10)),
            0.3 - HIDDEN_DEPTH,
            "a different slot is unaffected"
        );
    }

    #[test]
    fn player_shaman_building_tracks_only_the_players_own_shaman() {
        let mut map = GameMap::sandbox_walk();
        assert!(!player_shaman_building(&map));
        let shaman = map
            .units
            .iter_mut()
            .find(|u| {
                u.owner == game_core::tribes::Owner::Tribe(PLAYER)
                    && u.kind == game_core::unit::UnitKind::Shaman
            })
            .unwrap();
        shaman.action = Action::BuildingSite(game_core::site::SiteBuildState::Settling(
            game_core::time::Countdown::new(game_core::time::Ticks::new(1)),
        ));
        assert!(player_shaman_building(&map));
    }

    #[test]
    fn stones_stand_on_the_octagons_cell_centres() {
        let s = ReincarnationSite::at_cell(game_core::tribes::TribeId::Red, (10, 20), 0);
        let parts = site_parts(&s);
        assert_eq!(parts.len(), SLOTS.len());
        for (p, &(dx, dz)) in parts.iter().zip(&SLOTS) {
            assert_eq!(
                p.ground.at,
                Vec2::new(10.5 + dx as f32, 20.5 + dz as f32),
                "on its cell's centre"
            );
            let d = p.ground.at.distance(Vec2::new(10.5, 20.5));
            assert!(
                d == 3.0 || (d - 8f32.sqrt()).abs() < 1e-5,
                "3 cells on the axes, (2, 2) on the diagonals: {d}"
            );
        }
    }
}
