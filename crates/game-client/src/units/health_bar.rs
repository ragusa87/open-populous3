//! The health bar over a unit: made the first time it shows (most people never show one), then hidden and shown.

use super::{PLAYER, Selection, UnitView, health_color, unseen};
use crate::hover::{HoverTarget, Hoverable, Hovered};
use crate::world::CurrentMap;
use bevy::prelude::*;
use game_core::unit::Unit;

/// How high it stands over the feet, and its size (render units, unscaled).
pub const HEIGHT: f32 = 0.5;
const SIZE: Vec2 = Vec2::new(0.36, 0.045);

#[derive(Component)]
pub struct HealthBar;

/// The bar's coloured part, a child of its `HealthBar`; `shown`: the fraction last drawn, so the material is only
/// written (and prepared again for the GPU) as the health changes.
#[derive(Component)]
struct HealthFill {
    shown: f32,
}

/// Health bars over the player's damaged people, an option (the original's display flag, commands 100/101: the key
/// that sends them is not traced; ours is the options' Game tab, kept in the settings).
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HealthBars(pub bool);

/// Whether `u`'s health bar shows: selected or under the mouse (the generated art's own), or with the option on, one
/// of the player's damaged people, unless low on life (its sparkles show instead) or a ghost (rev/spell-art.md
/// "Status markers over people").
pub fn bar_shown(u: &Unit, picked: bool, generated: bool, option: bool) -> bool {
    let damaged =
        u.owner == PLAYER && !u.health.is_full() && !u.health.is_low() && !u.statuses.ghost;
    u.is_alive() && ((generated && picked) || (option && damaged))
}

/// The bars' shared parts; each fill has its own colour.
struct BarAssets {
    back: Handle<StandardMaterial>,
    bar: Handle<Mesh>,
    fill: Handle<Mesh>,
}

fn flat(c: Color) -> StandardMaterial {
    StandardMaterial {
        base_color: c,
        unlit: true,
        cull_mode: None,
        ..default()
    }
}

/// The fill's centre and width (render units) at `fraction` of the health: it empties towards the left.
fn fill_place(fraction: f32) -> (f32, f32) {
    let full = SIZE.x - 0.03;
    (-full * (1.0 - fraction) / 2.0, full * fraction)
}

fn show_bars(
    mut commands: Commands,
    map: Res<CurrentMap>,
    (clock, doorways): (Res<super::SimClock>, Res<crate::doorway::Doorways>),
    selection: Res<Selection>,
    hovered: Res<Hovered>,
    option: Res<HealthBars>,
    marker_art: Option<Res<super::markers::MarkerArt>>,
    views: Query<(Entity, &UnitView, &Hoverable, &Children)>,
    mut bars: Query<(&mut Visibility, &Children), With<HealthBar>>,
    mut fills: Query<(
        &mut HealthFill,
        &mut Transform,
        &MeshMaterial3d<StandardMaterial>,
    )>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut assets: Local<Option<BarAssets>>,
) {
    let generated = !marker_art.is_some_and(|a| a.original);
    for (view, id, hover, children) in &views {
        let Some(u) = map.0.unit(id.0) else {
            continue;
        };
        let under_mouse = hover.health && hovered.0 == Some(HoverTarget::Unit(u.id));
        let picked = selection.contains(u.id) || under_mouse;
        let shown = bar_shown(u, picked, generated, option.0)
            && !unseen(&map.0, u)
            && !clock.door_pos(u, &map.0, &doorways).1;
        let health = u.health.current() as f32 / u.health.max() as f32;
        let (x, width) = fill_place(health);
        let bar = children.iter().find(|&c| bars.contains(c));
        let Some((mut vis, parts)) = bar.and_then(|b| bars.get_mut(b).ok()) else {
            if shown {
                let art = assets.get_or_insert_with(|| BarAssets {
                    back: mats.add(flat(Color::srgb(0.05, 0.05, 0.05))),
                    bar: meshes.add(Rectangle::from_size(SIZE)),
                    fill: meshes.add(Rectangle::new(1.0, SIZE.y * 0.6)),
                });
                let fill = (
                    HealthFill { shown: health },
                    Mesh3d(art.fill.clone()),
                    MeshMaterial3d(mats.add(flat(health_color(health)))),
                    Transform::from_xyz(x, 0.0, 0.005).with_scale(Vec3::new(width, 1.0, 1.0)),
                );
                commands.entity(view).with_child((
                    HealthBar,
                    Mesh3d(art.bar.clone()),
                    MeshMaterial3d(art.back.clone()),
                    Transform::from_xyz(0.0, HEIGHT, 0.0),
                    Visibility::Inherited,
                    children![fill],
                ));
            }
            continue;
        };
        vis.set_if_neq(if shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        let mut fills = fills.iter_many_mut(parts);
        while let Some(Ok((mut fill, mut t, mat))) = fills.fetch_next() {
            if fill.shown == health {
                continue;
            }
            fill.shown = health;
            (t.translation.x, t.scale.x) = (x, width);
            if let Some(mut m) = mats.get_mut(&mat.0) {
                m.base_color = health_color(health);
            }
        }
    }
}

pub struct HealthBarPlugin;

impl Plugin for HealthBarPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<HealthBars>().add_systems(
            Update,
            show_bars
                .after(super::UnitViews)
                .in_set(crate::menu::Gameplay),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::map::GameMap;
    use game_core::unit::UnitKind;

    #[test]
    fn health_bars_over_own_damaged_people_with_the_option() {
        let map = game_core::map::GameMap::sandbox_units();
        let mut own = map
            .units
            .iter()
            .find(|u| u.owner == PLAYER && u.kind == UnitKind::Brave)
            .unwrap()
            .clone();
        own.health = game_core::health::Health::full(800);
        assert!(!bar_shown(&own, false, true, true), "full: none");
        assert!(
            bar_shown(&own, true, true, false),
            "the generated art's own, when picked"
        );
        assert!(
            !bar_shown(&own, true, false, false),
            "the original's arrow instead"
        );
        own.health = game_core::health::Health::new(500, 800);
        assert!(
            bar_shown(&own, false, false, true) && !bar_shown(&own, false, false, false),
            "damaged, the option on"
        );
        own.health = game_core::health::Health::new(200, 800);
        assert!(
            !bar_shown(&own, false, false, true),
            "low: its sparkles instead"
        );
        let mut foe = own.clone();
        foe.owner = game_core::tribes::Owner::Tribe(game_core::tribes::TribeId::Red);
        foe.health = game_core::health::Health::new(500, 800);
        assert!(!bar_shown(&foe, false, false, true), "only the player's");
    }

    #[test]
    fn a_bar_empties_towards_the_left() {
        assert_eq!(fill_place(1.0), (0.0, SIZE.x - 0.03));
        let (x, width) = fill_place(0.5);
        assert!((x - width / 2.0 + (SIZE.x - 0.03) / 2.0).abs() < 1e-6);
    }

    #[test]
    fn a_unit_gets_its_bar_when_first_shown_and_keeps_it() {
        use bevy::ecs::system::RunSystemOnce;
        let map = GameMap::sandbox_units();
        let id = map.units.iter().find(|u| u.owner == PLAYER).unwrap().id;
        let mut app = App::new();
        app.init_resource::<Selection>()
            .init_resource::<Hovered>()
            .init_resource::<HealthBars>()
            .init_resource::<super::super::SimClock>()
            .init_resource::<crate::doorway::Doorways>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .insert_resource(CurrentMap(map));
        app.world_mut()
            .spawn((UnitView(id), Hoverable::default()))
            .with_child(Transform::default());
        let bars = |app: &mut App, picked: bool| {
            let mut selection = app.world_mut().resource_mut::<Selection>();
            selection.units = if picked { vec![id] } else { Vec::new() };
            app.world_mut().run_system_once(show_bars).unwrap();
            let world = app.world_mut();
            world
                .query_filtered::<&Visibility, With<HealthBar>>()
                .iter(world)
                .map(|v| *v != Visibility::Hidden)
                .collect::<Vec<_>>()
        };
        assert!(bars(&mut app, false).is_empty(), "none until one shows");
        assert_eq!(bars(&mut app, true), [true]);
        assert_eq!(bars(&mut app, false), [false], "kept, hidden");
        assert_eq!(bars(&mut app, true), [true], "and used again");
    }
}
