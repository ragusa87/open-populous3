//! Puts the planet view's marks (`marks::marks`) on the screen: one image node per mark on the overlay camera,
//! placed where the game camera sees its ground point, at the original's pixel size scaled from its 480-line
//! screen. A pool of nodes reused by index; all hidden outside the planet view.

use super::globe_mesh::screen_of;
#[cfg(test)]
use super::marks::Look;
use super::marks::{Mark, MarkKind, SWORDS_SPRITE, Shape, StandIn, hut_icon, marks};
use super::projection::Disc;
use super::projection::ORIGINAL_LINES;
use super::shapes::{self, Pixels};
use crate::camera::{CameraRig, GameCamera, OverlayCamera};
use crate::tooltip::{IconImages, pixel_image};
use crate::units::PLAYER;
use crate::units::procedural::tribe_rgb;
use crate::world::CurrentMap;
use bevy::prelude::*;
use game_core::tribes::{Owner, TribeId};
use std::collections::HashMap;

/// Under the HUD's own nodes and the cursor.
const Z_BASE: i32 = 100;
/// A wild owner's colour (wildmen, nobody's things).
const WILD: [u8; 3] = [170, 140, 100];

/// Which picture a mark uses (one image each, made once).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Picture {
    Person(Shape, Owner, bool),
    Sprite(usize),
    StandIn(StandIn, Owner),
    Hut(Owner, u8, u8),
    Tree,
    Pillar(TribeId),
    Swords,
    Bees(u8),
    Fire,
}

fn rgb(owner: Owner) -> [u8; 3] {
    owner.tribe().map_or(WILD, |t| tribe_rgb(t as u8))
}

/// The picture of `kind`: the original sprite when there is one and it is loaded (`original`), else ours.
fn picture(kind: MarkKind, mut original: impl FnMut(usize) -> bool) -> Picture {
    match kind {
        MarkKind::Person {
            shape,
            owner,
            translucent,
        } => Picture::Person(shape, owner, translucent),
        MarkKind::Icon {
            sprite,
            owner,
            stand_in,
        } => {
            if original(sprite) {
                Picture::Sprite(sprite)
            } else {
                Picture::StandIn(stand_in, owner)
            }
        }
        MarkKind::Hut {
            owner,
            places,
            inside,
        } => {
            let sprite = hut_icon(places, inside);
            if original(sprite) {
                Picture::Sprite(sprite)
            } else {
                Picture::Hut(owner, places, inside)
            }
        }
        MarkKind::Tree => Picture::Tree,
        MarkKind::Pillar(t) => Picture::Pillar(t),
        MarkKind::Fight => {
            if original(SWORDS_SPRITE) {
                Picture::Sprite(SWORDS_SPRITE)
            } else {
                Picture::Swords
            }
        }
        MarkKind::Bees(n) => Picture::Bees(n),
        MarkKind::Fire(sprite) => {
            if original(sprite) {
                Picture::Sprite(sprite)
            } else {
                Picture::Fire
            }
        }
    }
}

/// Drawing order: things under people, fights on top.
fn layer(kind: MarkKind) -> i32 {
    match kind {
        MarkKind::Tree => 0,
        MarkKind::Pillar(_) | MarkKind::Icon { .. } | MarkKind::Hut { .. } => 1,
        MarkKind::Fire(_) => 2,
        MarkKind::Person { .. } => 3,
        MarkKind::Bees(_) | MarkKind::Fight => 4,
    }
}

/// A mark's node's top-left corner and size (logical pixels) for its screen point `at`: centred, a fight's swords
/// and a fire's sprite bottom-centred.
fn place(kind: MarkKind, at: Vec2, size: Vec2) -> Vec2 {
    match kind {
        MarkKind::Fight | MarkKind::Fire(_) => at - Vec2::new(size.x / 2.0, size.y),
        _ => at - size / 2.0,
    }
}

#[derive(Resource, Default)]
struct MarkPool {
    nodes: Vec<Entity>,
    pictures: HashMap<Picture, (Handle<Image>, Vec2)>,
    shown: usize,
}

#[derive(Component)]
struct MarkNode;

fn made(p: Pixels, images: &mut Assets<Image>) -> (Handle<Image>, Vec2) {
    let size = Vec2::new(p.w as f32, p.h as f32);
    (images.add(pixel_image(p.w, p.h, p.px)), size)
}

#[allow(clippy::too_many_arguments)]
fn draw(
    rig: Res<CameraRig>,
    map: Res<CurrentMap>,
    panel: Res<crate::hud::PanelWidth>,
    cams: Query<&Camera, With<GameCamera>>,
    overlay: Single<Entity, With<OverlayCamera>>,
    mut icons: ResMut<IconImages>,
    mut images: ResMut<Assets<Image>>,
    mut pool: ResMut<MarkPool>,
    mut nodes: Query<
        (
            &mut Node,
            &mut ImageNode,
            &mut Visibility,
            &mut GlobalZIndex,
        ),
        With<MarkNode>,
    >,
    mut commands: Commands,
) {
    let globe = rig.globe.as_ref().filter(|g| g.shown());
    let view = cams.iter().next().and_then(Camera::logical_viewport_size);
    let shown = match (globe, view) {
        (Some(g), Some(view)) => {
            let map = &map.0;
            let scale = view.y / ORIGINAL_LINES;
            let disc = Disc::in_window(panel.0, view.x, view.y);
            let (t, flat_px) = (g.flatness(), g.flat_px_per_cell());
            let project =
                |m: &Mark| screen_of(&disc, Vec2::new(m.at.0, m.at.1), rig.focus, t, flat_px);
            let mut placed = Vec::new();
            for m in marks(map, PLAYER, map.now.to_wire()) {
                let Some(screen) = project(&m) else { continue };
                let pic = picture(m.kind, |i| {
                    icons.original() && icons.sprite(i, &mut images).is_some()
                });
                let (image, size) = match pool.pictures.get(&pic) {
                    Some(made) => made.clone(),
                    None => {
                        let new = match pic {
                            Picture::Person(shape, owner, t) => {
                                made(shapes::person(shape, rgb(owner), t), &mut images)
                            }
                            Picture::Sprite(i) => {
                                icons.sprite(i, &mut images).expect("checked loaded")
                            }
                            Picture::StandIn(kind, owner) => {
                                made(shapes::stand_in(kind, rgb(owner)), &mut images)
                            }
                            Picture::Hut(owner, places, inside) => {
                                made(shapes::hut(places, inside, rgb(owner)), &mut images)
                            }
                            Picture::Tree => made(shapes::tree(), &mut images),
                            Picture::Pillar(t) => {
                                made(shapes::pillar(tribe_rgb(t as u8)), &mut images)
                            }
                            Picture::Swords => made(shapes::swords(), &mut images),
                            Picture::Bees(n) => made(shapes::bees(n), &mut images),
                            Picture::Fire => made(shapes::fire(), &mut images),
                        };
                        pool.pictures.insert(pic, new.clone());
                        new
                    }
                };
                let size = size * scale * rim_scale(disc.mark_scale(screen), t);
                placed.push((place(m.kind, screen, size), size, image, layer(m.kind)));
            }
            while pool.nodes.len() < placed.len() {
                let e = commands
                    .spawn((
                        MarkNode,
                        Node {
                            position_type: PositionType::Absolute,
                            ..default()
                        },
                        ImageNode::default(),
                        Visibility::Hidden,
                        GlobalZIndex(Z_BASE),
                        Pickable::IGNORE,
                        UiTargetCamera(*overlay),
                    ))
                    .id();
                pool.nodes.push(e);
            }
            for (&e, (corner, size, image, layer)) in pool.nodes.iter().zip(placed.iter()) {
                let Ok((mut node, mut img, mut vis, mut z)) = nodes.get_mut(e) else {
                    continue;
                };
                node.left = px(corner.x);
                node.top = px(corner.y);
                node.width = px(size.x);
                node.height = px(size.y);
                if img.image != *image {
                    img.image = image.clone();
                }
                vis.set_if_neq(Visibility::Inherited);
                z.set_if_neq(GlobalZIndex(Z_BASE + layer));
            }
            placed.len()
        }
        _ => 0,
    };
    for &e in pool
        .nodes
        .iter()
        .skip(shown)
        .take(pool.shown.saturating_sub(shown))
    {
        if let Ok((_, _, mut vis, _)) = nodes.get_mut(e) {
            vis.set_if_neq(Visibility::Hidden);
        }
    }
    pool.shown = shown;
}

/// A mark's size on the globe: `Disc::mark_scale` on the sphere, full size on the morph's flat end (`t` 1).
fn rim_scale(on_sphere: f32, t: f32) -> f32 {
    on_sphere + (1.0 - on_sphere) * t
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<MarkPool>()
        .add_systems(PostUpdate, draw.before(bevy::ui::UiSystems::Prepare));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fight_stands_on_its_point_the_rest_is_centred() {
        let size = Vec2::new(10.0, 20.0);
        assert_eq!(
            place(MarkKind::Fight, Vec2::new(50.0, 50.0), size),
            Vec2::new(45.0, 30.0)
        );
        assert_eq!(
            place(MarkKind::Tree, Vec2::new(50.0, 50.0), size),
            Vec2::new(45.0, 40.0)
        );
    }

    #[test]
    fn marks_shrink_at_the_rim_only_on_the_sphere() {
        assert_eq!(rim_scale(0.5, 0.0), 0.5);
        assert_eq!(rim_scale(0.5, 1.0), 1.0);
        assert_eq!(rim_scale(1.0, 0.3), 1.0);
    }

    #[test]
    fn icons_fall_back_to_ours_without_the_sprites() {
        let icon = MarkKind::Icon {
            sprite: 121,
            owner: Owner::Tribe(TribeId::Red),
            stand_in: StandIn::Building(Look::Vault),
        };
        assert_eq!(picture(icon, |_| true), Picture::Sprite(121));
        assert_eq!(
            picture(icon, |_| false),
            Picture::StandIn(StandIn::Building(Look::Vault), Owner::Tribe(TribeId::Red))
        );
        assert_eq!(picture(MarkKind::Fight, |_| false), Picture::Swords);
        let hut = MarkKind::Hut {
            owner: Owner::Tribe(TribeId::Blue),
            places: 4,
            inside: 2,
        };
        assert_eq!(picture(hut, |_| true), Picture::Sprite(140));
        assert_eq!(
            picture(hut, |_| false),
            Picture::Hut(Owner::Tribe(TribeId::Blue), 4, 2)
        );
    }
}
