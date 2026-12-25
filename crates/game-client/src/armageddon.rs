//! Armageddon, client side (`docs/specs/outcome.md` "Armageddon"; `docs/todo/spells.md` for what's left): while a match is active
//! (`GameMap::armageddon`, "the Armageddon flag") the player is locked out and the camera flies to the arena, then
//! turns around it for the whole match (`orbit_yaw`), under a dark red tint, the screen flashing white as it takes
//! effect, with a bar per tribe of its fighters left.

use crate::camera::CameraRig;
use crate::menu::AppState;
use crate::units::SimClock;
use crate::world::CurrentMap;
use bevy::prelude::*;
use pop3_format::WORLD_UNITS_PER_CELL;

/// Whether a match is active right now, and where (cells) — the one place the client reads
/// `GameMap::armageddon()`.
#[derive(Resource, Default)]
pub struct ArmageddonWatch {
    game: u32,
    at: Option<Vec2>,
}

pub struct ArmageddonPlugin;

impl Plugin for ArmageddonPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ArmageddonWatch>()
            .add_systems(Startup, spawn_veil)
            .add_systems(Update, track_armageddon.in_set(crate::menu::Gameplay))
            .add_systems(
                Update,
                (veil, survivors)
                    .after(track_armageddon)
                    .in_set(crate::menu::Gameplay),
            )
            .add_systems(
                Update,
                auto_camera_armageddon
                    .in_set(crate::menu::Gameplay)
                    .run_if(armageddon_active),
            );
    }
}

/// `true` while a match is active — the run condition `camera_input`, `select_and_order` and the spell-casting
/// systems gate themselves on, so the player can't look around, select a unit, give an order, or cast anything
/// (backed by the real guarantee, `GameMap::apply`'s command lock — this is UI-level so it doesn't look
/// responsive when it isn't).
pub fn armageddon_active(watch: Res<ArmageddonWatch>) -> bool {
    watch.at.is_some()
}

/// `true` while the player can't meaningfully act at all because of Armageddon specifically: a match
/// resolving, or the game already over (`AppState::Ended`) — the match keeps running past the win/lose
/// dialog (`game_end.rs`, the "victory lap" epilogue, `docs/specs/outcome.md`). One of the four cases
/// `input_lock::input_locked` composes for every manual-input system (camera, selection, orders,
/// spell-casting) instead of leaving `Gameplay` to stop them.
pub fn input_locked(watch: Res<ArmageddonWatch>, state: Res<State<AppState>>) -> bool {
    armageddon_active(watch) || *state.get() == AppState::Ended
}

fn track_armageddon(
    map: Res<CurrentMap>,
    clock: Res<SimClock>,
    mut watch: ResMut<ArmageddonWatch>,
) {
    if watch.game != clock.game {
        *watch = ArmageddonWatch {
            game: clock.game,
            at: None,
        };
    }
    watch.at = map
        .0
        .armageddon()
        .map(|(x, z)| Vec2::new(x as f32, z as f32) / WORLD_UNITS_PER_CELL as f32);
}

/// Over the world, under the panel: the flash, then the tint.
#[derive(Component)]
struct Veil;

/// The row of bars, one a tribe.
#[derive(Component)]
struct Survivors;

/// Seconds the flash takes to fade into the tint, and the tint: linear, with its opacity [ours].
const FLASH_SECS: f32 = 0.9;
const TINT: LinearRgba = LinearRgba::new(0.16, 0.02, 0.01, 0.28);
/// A tribe's bar, whole, pixels.
const BAR: Vec2 = Vec2::new(150.0, 10.0);

/// The veil's colour `secs` into the match.
pub fn veil_colour(secs: f32) -> LinearRgba {
    let p = (secs / FLASH_SECS).clamp(0.0, 1.0);
    let white = LinearRgba::new(1.0, 1.0, 1.0, 0.95);
    white.mix(&TINT, 1.0 - (1.0 - p) * (1.0 - p))
}

fn spawn_veil(mut commands: Commands) {
    let over_the_map = || Node {
        position_type: PositionType::Absolute,
        top: px(0),
        right: px(0),
        ..default()
    };
    commands.spawn((
        Veil,
        crate::hud::RightOfPanel(0.0),
        crate::hud::AbovePanel::Bottom(0.0),
        Node {
            bottom: px(0),
            ..over_the_map()
        },
        BackgroundColor(Color::NONE),
        GlobalZIndex(-1),
        Pickable::IGNORE,
        Visibility::Hidden,
    ));
    commands.spawn((
        Survivors,
        crate::hud::RightOfPanel(0.0),
        Node {
            top: px(14),
            justify_content: JustifyContent::Center,
            column_gap: px(14),
            ..over_the_map()
        },
        Pickable::IGNORE,
    ));
}

fn veil(
    watch: Res<ArmageddonWatch>,
    time: Res<Time>,
    mut secs: Local<f32>,
    mut veils: Query<(&mut BackgroundColor, &mut Visibility), With<Veil>>,
) {
    let on = watch.at.is_some();
    *secs = if on { *secs + time.delta_secs() } else { 0.0 };
    for (mut colour, mut vis) in &mut veils {
        vis.set_if_neq(if on {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if on {
            colour.set_if_neq(BackgroundColor(veil_colour(*secs).into()));
        }
    }
}

/// Each tribe's fighters left (its shaman not counted), in tribe order: every tribe seen in the match, gone or not.
fn fighters(map: &game_core::map::GameMap) -> [usize; 4] {
    let mut left = [0; 4];
    for u in map
        .units
        .iter()
        .filter(|u| u.is_alive() && u.kind != game_core::unit::UnitKind::Shaman)
    {
        if let Some(t) = u.owner.tribe() {
            left[t.as_usize()] += 1;
        }
    }
    left
}

/// The bars, drawn again when a count changes: each as long as the share left of what the tribe came with.
fn survivors(
    mut commands: Commands,
    map: Res<CurrentMap>,
    rows: Query<Entity, With<Survivors>>,
    mut came: Local<Option<[usize; 4]>>,
    mut shown: Local<Option<[usize; 4]>>,
) {
    let left = map.0.armageddon_match().map(|m| {
        let left = fighters(&map.0);
        came.get_or_insert_with(|| {
            let mut all = left;
            for t in game_core::tribes::TribeId::ALL {
                if !m.standing().any(|s| s == t) {
                    all[t.as_usize()] = 0;
                }
            }
            all
        });
        left
    });
    if left.is_none() {
        *came = None;
    }
    if *shown == left {
        return;
    }
    *shown = left;
    let Ok(row) = rows.single() else { return };
    commands.entity(row).despawn_children();
    let (Some(left), Some(came)) = (left, *came) else {
        return;
    };
    commands.entity(row).with_children(|r| {
        for t in game_core::tribes::TribeId::ALL {
            let (left, came) = (left[t.as_usize()], came[t.as_usize()]);
            if came == 0 {
                continue;
            }
            r.spawn((
                Node {
                    width: px(BAR.x),
                    height: px(BAR.y),
                    border: UiRect::all(px(1)),
                    box_sizing: BoxSizing::ContentBox,
                    ..default()
                },
                BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)),
                BorderColor::all(Color::BLACK),
                Pickable::IGNORE,
            ))
            .with_child((
                Node {
                    width: percent(100.0 * left as f32 / came as f32),
                    height: percent(100),
                    ..default()
                },
                BackgroundColor(crate::sites::tribe_color(t)),
                Pickable::IGNORE,
            ));
        }
    });
}

/// The camera's turn around the arena, radians a second (`[ours]`): a full turn in about 40 s.
pub const ORBIT_SPEED: f32 = std::f32::consts::TAU / 40.0;
/// How far out and how steeply it looks at the arena while turning (`[ours]`): the whole arena in view.
pub const ORBIT_DISTANCE: f32 = 34.0;
pub const ORBIT_PITCH: f32 = 0.6;

/// The camera's yaw `dt` seconds of orbiting after `yaw`, kept in `[0, TAU)`.
pub fn orbit_yaw(yaw: f32, dt: f32) -> f32 {
    (yaw + ORBIT_SPEED * dt).rem_euclid(std::f32::consts::TAU)
}

/// Flies the camera to the match's arena, framing it whole, then turns around it for as long as the match lasts.
fn auto_camera_armageddon(
    time: Res<Time>,
    watch: Res<ArmageddonWatch>,
    mut rig: ResMut<CameraRig>,
    mut at: Local<Option<Vec2>>,
) {
    if *at != watch.at {
        *at = watch.at;
        if let Some(to) = watch.at {
            rig.fly_to(to);
            rig.set_ground_view(ORBIT_PITCH, ORBIT_DISTANCE);
        }
    }
    rig.yaw = orbit_yaw(rig.yaw, time.delta_secs());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_flash_fades_into_the_tint() {
        assert!(veil_colour(0.0).red > 0.99 && veil_colour(0.0).alpha > 0.9);
        assert!(veil_colour(0.3).alpha < veil_colour(0.1).alpha);
        let end = veil_colour(FLASH_SECS * 3.0);
        assert!((end.alpha - TINT.alpha).abs() < 1e-5 && (end.red - TINT.red).abs() < 1e-5);
    }

    #[test]
    fn the_orbit_turns_steadily_and_wraps() {
        assert!((orbit_yaw(0.0, 10.0) - ORBIT_SPEED * 10.0).abs() < 1e-5);
        assert!(
            orbit_yaw(std::f32::consts::TAU - 0.01, 1.0) < 1.0,
            "wrapped"
        );
    }
}
