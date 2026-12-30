//! The prayer gauge over a totem or a pyramid of knowledge someone of the player prays at (docs/specs/worship.md
//! "Shared: the prayer gauge") [ours]: a bar facing the camera, and under it one pip per prayer counted, lit for those
//! there. Only with our own art: the original shows it in the tooltip alone.

use crate::camera::{CameraRig, CurveParamsRes};
use crate::grounded::{Grounded, render_pos};
use crate::object_scale::{ObjectGroup, ObjectScale};
use crate::totems::TotemView;
use crate::units::PLAYER;
use crate::world::{CurrentMap, LevelList};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use game_core::map::GameMap;
use game_core::totem::Totem;
use game_core::unit::{Action, WorshipAt};
use game_core::vault::FULL;

/// The bar's size and its fill's, cells.
const SIZE: Vec2 = Vec2::new(1.1, 0.13);
const INSIDE: Vec2 = Vec2::new(1.04, 0.07);
/// A pip's side and the step between two; how far their row is under the bar.
const PIP: f32 = 0.09;
const PIP_STEP: f32 = 0.14;
const PIPS_BELOW: f32 = 0.15;
/// Over a totem's top, and over a pyramid's ground (above its icon), cells.
const OVER_TOTEM: f32 = 0.45;
const OVER_VAULT: f32 = 3.5;

const BACK: Color = Color::srgb(0.05, 0.05, 0.05);
const FILL: Color = Color::srgb(0.95, 0.8, 0.3);
const LIT: Color = Color::srgb(1.0, 0.95, 0.75);
const UNLIT: Color = Color::srgb(0.22, 0.2, 0.17);

/// How far a prayer of the player is: `fill` 0 to 1, `counted` of the `needed` prayers there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prayer {
    pub fill: f32,
    pub counted: u16,
    pub needed: u16,
}

impl Prayer {
    fn shown(self) -> Option<Self> {
        (self.fill > 0.0 || self.counted > 0).then_some(self)
    }
}

/// The player's prayer at totem `t`, None when nobody prays and its gauge is empty.
pub fn at_totem(map: &GameMap, t: &Totem) -> Option<Prayer> {
    if t.is_exhausted() || t.dormant {
        return None;
    }
    let ours = |&&id: &&_| map.unit(id).is_some_and(|u| u.owner == PLAYER);
    Prayer {
        fill: t.gauges[PLAYER as usize].min(t.full()) as f32 / t.full().max(1) as f32,
        counted: (t.queue.iter().filter(ours).count() as u16).min(t.prayers),
        needed: t.prayers,
    }
    .shown()
}

/// The shaman's prayer at the pyramid `b`, None when it has none under way.
pub fn at_vault(map: &GameMap, b: &game_core::building::Building) -> Option<Prayer> {
    let vault = b.vault?;
    let at = WorshipAt::Vault { corner: (b.x, b.z) };
    let there = map.units.iter().any(|u| {
        u.owner == PLAYER
            && u.is_alive()
            && (u.action == Action::Worshipping { at }
                || u.inside.is_some_and(|i| i.building == b.id))
    });
    let fill = vault.progress_permille() as f32 / FULL as f32;
    let shown = matches!(vault.phase, game_core::vault::VaultPhase::Praying { .. });
    Prayer {
        fill,
        counted: there as u16,
        needed: 1,
    }
    .shown()
    .filter(|_| shown)
}

/// Where each of `n` pips stands along the row, centred.
pub fn pip_places(n: u16) -> impl Iterator<Item = f32> {
    let first = -(n.saturating_sub(1) as f32) * PIP_STEP / 2.0;
    (0..n).map(move |i| first + i as f32 * PIP_STEP)
}

/// The fill's centre along the bar at `fill`: it fills from the left.
fn fill_centre(fill: f32) -> f32 {
    -INSIDE.x * (1.0 - fill) / 2.0
}

#[derive(Clone)]
struct Art {
    quad: Handle<Mesh>,
    back: Handle<StandardMaterial>,
    fill: Handle<StandardMaterial>,
    lit: Handle<StandardMaterial>,
    unlit: Handle<StandardMaterial>,
}

/// A bar on screen, its parts drawn for `needed` prayers.
#[derive(Component)]
struct PrayerBar {
    needed: u16,
}

#[derive(Component, Clone, Copy)]
enum Part {
    Fill,
    Pip(u16),
}

type Parts<'w, 's> = Query<
    'w,
    's,
    (
        &'static Part,
        &'static mut Transform,
        &'static mut MeshMaterial3d<StandardMaterial>,
    ),
    Without<PrayerBar>,
>;

/// The bar whose parts are `children` shows `prayer`.
fn pose(art: &Art, prayer: Prayer, children: &Children, parts: &mut Parts) {
    for &child in children {
        // Its backs are no part to move.
        let Ok((part, mut t, mut mat)) = parts.get_mut(child) else {
            continue;
        };
        match *part {
            Part::Fill => {
                t.translation.x = fill_centre(prayer.fill);
                t.scale.x = (INSIDE.x * prayer.fill).max(1e-3);
            }
            Part::Pip(i) => {
                let want = if i < prayer.counted {
                    &art.lit
                } else {
                    &art.unlit
                };
                if mat.0 != *want {
                    mat.0 = want.clone();
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn show_bars(
    mut commands: Commands,
    map: Res<CurrentMap>,
    levels: Res<LevelList>,
    rig: Res<CameraRig>,
    params: Res<CurveParamsRes>,
    scale: Res<ObjectScale>,
    totems: Query<&TotemView>,
    mut bars: Query<(Entity, &PrayerBar, &mut Transform, &Children), Without<Part>>,
    mut parts: Parts,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut art: Local<Option<Art>>,
) {
    let map = &map.0;
    let mut wanted: Vec<(Vec3, Prayer)> = Vec::new();
    if !levels.original_art {
        let mut add = |at: (u16, u16), height: f32, prayer: Prayer| {
            let at = Vec2::new(at.0 as f32, at.1 as f32) / pop3_format::WORLD_UNITS_PER_CELL as f32;
            let ground = Grounded { at, half: 0.0 };
            if !crate::fog::hidden_at(map, at)
                && let Some(foot) = render_pos(&map.terrain, &ground, rig.focus, &params.0)
            {
                wanted.push((foot + Vec3::Y * height, prayer));
            }
        };
        for view in &totems {
            if let Some(t) = map.totem(view.id)
                && let Some(prayer) = at_totem(map, t)
            {
                let top = view.top * scale.get(ObjectGroup::Scenery);
                add((t.x, t.z), top + OVER_TOTEM, prayer);
            }
        }
        for b in &map.buildings {
            if let Some(prayer) = at_vault(map, b) {
                let height = OVER_VAULT * scale.get(ObjectGroup::Buildings);
                add(b.centre(), height, prayer);
            }
        }
    }
    let facing = Quat::from_rotation_y(rig.yaw) * Quat::from_rotation_x(-rig.pitch);
    // Each bar on screen takes a prayer of as many people; one left over goes, a prayer left over gets a new one.
    for (e, bar, mut place, children) in &mut bars {
        let Some(k) = wanted.iter().position(|(_, p)| p.needed == bar.needed) else {
            commands.entity(e).despawn();
            continue;
        };
        let (at, prayer) = wanted.swap_remove(k);
        *place = Transform::from_translation(at).with_rotation(facing);
        if let Some(art) = art.as_ref() {
            pose(art, prayer, children, &mut parts);
        }
    }
    for (at, prayer) in wanted {
        let art = art.get_or_insert_with(|| {
            let mut flat = |c: Color| {
                mats.add(StandardMaterial {
                    base_color: c,
                    unlit: true,
                    cull_mode: None,
                    ..default()
                })
            };
            Art {
                quad: meshes.add(Rectangle::new(1.0, 1.0)),
                back: flat(BACK),
                fill: flat(FILL),
                lit: flat(LIT),
                unlit: flat(UNLIT),
            }
        });
        let quad = |mat: &Handle<StandardMaterial>, at: Vec3, size: Vec2| {
            (
                Mesh3d(art.quad.clone()),
                MeshMaterial3d(mat.clone()),
                Transform::from_translation(at).with_scale(size.extend(1.0)),
                NotShadowCaster,
                crate::hover::NoOutline,
            )
        };
        commands
            .spawn((
                PrayerBar {
                    needed: prayer.needed,
                },
                Transform::from_translation(at).with_rotation(facing),
                Visibility::default(),
            ))
            .with_children(|bar| {
                bar.spawn(quad(&art.back, Vec3::ZERO, SIZE));
                let width = Vec2::new((INSIDE.x * prayer.fill).max(1e-3), INSIDE.y);
                let at = Vec3::new(fill_centre(prayer.fill), 0.0, 0.01);
                bar.spawn((quad(&art.fill, at, width), Part::Fill));
                for (i, x) in pip_places(prayer.needed).enumerate() {
                    let at = Vec3::new(x, -PIPS_BELOW, 0.0);
                    let edge = Vec2::splat(PIP + 0.03);
                    bar.spawn(quad(&art.back, at, edge));
                    let mat = if (i as u16) < prayer.counted {
                        &art.lit
                    } else {
                        &art.unlit
                    };
                    let front = at + Vec3::Z * 0.01;
                    bar.spawn((quad(mat, front, Vec2::splat(PIP)), Part::Pip(i as u16)));
                }
            });
    }
}

pub struct PrayerBarPlugin;

impl Plugin for PrayerBarPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, show_bars.after(crate::units::run_ticks));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;
    use game_core::building::BuildingKind;
    use game_core::time::Ticks;

    #[test]
    fn a_totem_shows_the_player_s_prayer_only() {
        let mut map = GameMap::sandbox_worship();
        let k = map.totems.iter().position(|t| !t.shaman_only).unwrap();
        assert_eq!(at_totem(&map, &map.totems[k]), None, "nobody prays");
        let braves: Vec<_> = map
            .units
            .iter()
            .filter(|u| u.owner == PLAYER && u.kind == game_core::unit::UnitKind::Brave)
            .map(|u| u.id)
            .collect();
        map.totems[k].queue = braves.clone();
        let t = &map.totems[k];
        let prayer = at_totem(&map, t).unwrap();
        assert_eq!(prayer.counted, t.prayers.min(braves.len() as u16));
        assert_eq!((prayer.needed, prayer.fill), (t.prayers, 0.0));
        for u in &mut map.units {
            u.owner = game_core::tribes::TribeId::Red.into();
        }
        assert_eq!(at_totem(&map, &map.totems[k]), None, "another tribe's");
    }

    #[test]
    fn a_pyramid_shows_the_shaman_s_prayer_until_it_gives() {
        let mut map = GameMap::sandbox_worship();
        let k = (map.buildings.iter())
            .position(|b| b.kind == BuildingKind::Vault)
            .unwrap();
        assert_eq!(at_vault(&map, &map.buildings[k]), None);
        let shaman = map.shaman_of(PLAYER).unwrap().id;
        for c in map.worship_orders(PLAYER, &[shaman], k) {
            map.apply(&c);
        }
        let seen: Vec<Option<Prayer>> = (0..200)
            .map(|_| {
                map.run(Ticks::new(8));
                at_vault(&map, &map.buildings[k])
            })
            .collect();
        assert!(
            seen.iter()
                .flatten()
                .any(|p| p.counted == 1 && p.fill > 0.5)
        );
        assert_eq!(seen.last(), Some(&None), "given: gone");
    }

    #[test]
    fn a_bar_on_screen_follows_its_prayer() {
        let mut world = World::new();
        let mut mats = Assets::<StandardMaterial>::default();
        let mut mat = || mats.add(StandardMaterial::default());
        let art = Art {
            quad: Handle::default(),
            back: mat(),
            fill: mat(),
            lit: mat(),
            unlit: mat(),
        };
        let bar = world.spawn_empty().id();
        let mut part = |part: Option<Part>| {
            let mat = MeshMaterial3d(art.unlit.clone());
            let e = world.spawn((Transform::default(), mat, ChildOf(bar))).id();
            if let Some(part) = part {
                world.entity_mut(e).insert(part);
            }
            e
        };
        // As spawned: a back before what moves.
        part(None);
        let fill = part(Some(Part::Fill));
        part(None);
        let pips = [0, 1].map(|i| part(Some(Part::Pip(i))));
        let shown = art.clone();
        let show = move |bars: Query<&Children>, mut parts: Parts| {
            let prayer = Prayer {
                fill: 0.5,
                counted: 1,
                needed: 2,
            };
            pose(&shown, prayer, bars.single().unwrap(), &mut parts);
        };
        world.run_system_once(show).unwrap();
        let lit = |e| world.get::<MeshMaterial3d<StandardMaterial>>(e).unwrap().0 == art.lit;
        assert_eq!(
            world.get::<Transform>(fill).unwrap().scale.x,
            INSIDE.x / 2.0
        );
        assert_eq!(pips.map(lit), [true, false]);
    }

    #[test]
    fn pips_stand_in_a_centred_row() {
        assert_eq!(pip_places(1).collect::<Vec<_>>(), [0.0]);
        let row: Vec<f32> = pip_places(8).collect();
        assert_eq!(row.len(), 8);
        assert!((row[0] + row[7]).abs() < 1e-6);
        assert_eq!(fill_centre(1.0), 0.0);
        assert!(fill_centre(0.0) < 0.0);
    }
}
