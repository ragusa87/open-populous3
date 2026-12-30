//! The hovered person, or wood pile: four corner brackets round its sprite as drawn on screen, pulsing
//! (rev/camera.md "The hovered person (and any hovered sprite)" [exe]); whose are marked: `hover::stands_out`. One just
//! clicked as a target flashes with more of them.

use crate::camera::GameCamera;
use crate::hover::{HoverSystems, HoverTarget, Hovered, Pointing, stands_out};
use crate::units::UnitSprite;
use crate::wood::{WoodBody, WoodView};
use crate::world::CurrentMap;
use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;

/// A bracket's length along the box's sides, in pixels of the original's 480-line screen; its lines are 1 thick.
const LENGTH: f32 = 6.0;
const LINES: f32 = 480.0;
/// Boxes drawn, each 1 px further out than the one before.
const BOXES: usize = 2;
/// Those of a target just clicked, on every other drawn frame.
const FLASH_BOXES: usize = 4;
/// How long it flashes, seconds [guess: "short" in the notes].
const FLASH: f32 = 0.5;
/// Their colour: tint 2 of the level's alpha table (rev/spell-art.md "Alpha tables and colour classes").
const TINT: Color = Color::srgb(0.898, 0.863, 0.839);
/// The pulse's length in drawn frames, and those a second (a guess: the original's draw rate is not measured).
const PULSE: u32 = 12;
const FRAMES_A_SECOND: f32 = 12.0;

/// The enemy just clicked as a target, and when (`Time`'s seconds).
#[derive(Resource, Default)]
pub struct JustClicked(pub Option<(HoverTarget, f32)>);

impl JustClicked {
    /// The target still flashing at `now`.
    fn flashing(&self, now: f32) -> Option<HoverTarget> {
        self.0
            .filter(|&(_, at)| now - at < FLASH)
            .map(|(target, _)| target)
    }
}

/// One corner of one box: right side or left, bottom or top.
#[derive(Component, Clone, Copy)]
struct Bracket {
    ring: usize,
    right: bool,
    bottom: bool,
}

pub struct HoverBracketsPlugin;

impl Plugin for HoverBracketsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<JustClicked>()
            .add_systems(Startup, spawn)
            .add_systems(
                Update,
                place.after(HoverSystems).in_set(crate::menu::Gameplay),
            );
    }
}

fn spawn(mut commands: Commands) {
    for ring in 0..FLASH_BOXES {
        for (right, bottom) in [(false, false), (true, false), (false, true), (true, true)] {
            commands.spawn((
                Bracket {
                    ring,
                    right,
                    bottom,
                },
                Node {
                    position_type: PositionType::Absolute,
                    ..default()
                },
                // Under the panel and everything else drawn over the map.
                GlobalZIndex(-1),
                BorderColor::all(Color::NONE),
                Visibility::Hidden,
                Pickable::IGNORE,
            ));
        }
    }
}

/// Their opacity on drawn frame `frame`: strength 15 down to 9 and back, of 16.
fn opacity(frame: u32) -> f32 {
    let k = frame % PULSE;
    (15 - k.min(PULSE - k)) as f32 / 16.0
}

/// Where the bracket on box `ring`'s corner stands round `sprite`: its top left, its size being `LENGTH` a side, all at
/// `scale` screen pixels to one of the original's.
fn corner(sprite: Rect, ring: usize, (right, bottom): (bool, bool), scale: f32) -> Vec2 {
    let outer = sprite.inflate((ring as f32 + 1.0) * scale);
    let along = |far: bool, min: f32, max: f32| if far { max - LENGTH * scale } else { min };
    Vec2::new(
        along(right, outer.min.x, outer.max.x),
        along(bottom, outer.min.y, outer.max.y),
    )
}

/// A sprite's quad as seen on screen: the box round its corners.
fn on_screen(cam: (&Camera, &GlobalTransform), quad: &Mesh, gt: &GlobalTransform) -> Option<Rect> {
    let VertexAttributeValues::Float32x3(corners) = quad.attribute(Mesh::ATTRIBUTE_POSITION)?
    else {
        return None;
    };
    let mut seen = corners.iter().map(|&p| {
        cam.0
            .world_to_viewport(cam.1, gt.transform_point(p.into()))
            .ok()
    });
    let first = seen.next()??;
    seen.try_fold(Rect::from_corners(first, first), |r, p| {
        Some(r.union_point(p?))
    })
}

#[allow(clippy::too_many_arguments)]
fn place(
    hovered: Res<Hovered>,
    clicked: Res<JustClicked>,
    pointing: Pointing,
    map: Res<CurrentMap>,
    time: Res<Time>,
    windows: Query<&Window>,
    cams: Query<(&Camera, &GlobalTransform), With<GameCamera>>,
    meshes: Res<Assets<Mesh>>,
    people: Query<(&UnitSprite, &Mesh3d, &GlobalTransform)>,
    woods: Query<(&WoodView, &Children)>,
    wood_bodies: Query<(&Mesh3d, &GlobalTransform), With<WoodBody>>,
    mut brackets: Query<(&Bracket, &mut Node, &mut BorderColor, &mut Visibility)>,
) {
    let frame = (time.elapsed_secs() * FRAMES_A_SECOND) as u32;
    let flash = clicked.flashing(time.elapsed_secs());
    let boxes = match flash {
        Some(_) if frame % 2 == 1 => 0,
        Some(_) => FLASH_BOXES,
        None => BOXES,
    };
    let sprite = flash
        .or(hovered
            .0
            .filter(|&t| stands_out(&map.0, t, pointing.active())))
        .and_then(|target| match target {
            HoverTarget::Unit(id) => people
                .iter()
                .find(|(s, ..)| s.0 == id)
                .map(|(_, mesh, gt)| (mesh, gt)),
            HoverTarget::Wood(i) => woods
                .iter()
                .find(|(v, _)| v.0 == i)
                .and_then(|(_, c)| c.iter().find_map(|e| wood_bodies.get(e).ok())),
            _ => None,
        });
    let rect = sprite
        .zip(cams.iter().next())
        .and_then(|((mesh, gt), cam)| on_screen(cam, meshes.get(&mesh.0)?, gt));
    let Some(rect) = rect else {
        for (.., mut vis) in &mut brackets {
            vis.set_if_neq(Visibility::Hidden);
        }
        return;
    };
    let scale = windows.iter().next().map_or(1.0, |w| w.height() / LINES);
    let color = TINT.with_alpha(opacity(if flash.is_some() { 0 } else { frame }));
    for (b, mut node, mut border, mut vis) in &mut brackets {
        if b.ring >= boxes {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        }
        let at = corner(rect, b.ring, (b.right, b.bottom), scale);
        let line = |drawn: bool| if drawn { px(scale) } else { px(0) };
        node.set_if_neq(Node {
            position_type: PositionType::Absolute,
            left: px(at.x),
            top: px(at.y),
            width: px(LENGTH * scale),
            height: px(LENGTH * scale),
            border: UiRect {
                left: line(!b.right),
                right: line(b.right),
                top: line(!b.bottom),
                bottom: line(b.bottom),
            },
            ..default()
        });
        border.set_if_neq(BorderColor::all(color));
        vis.set_if_neq(Visibility::Inherited);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_pulse_from_15_to_9_sixteenths_and_back_over_12_frames() {
        let s: Vec<f32> = (0..13).map(|f| opacity(f) * 16.0).collect();
        assert_eq!(
            s,
            [
                15., 14., 13., 12., 11., 10., 9., 10., 11., 12., 13., 14., 15.
            ]
        );
    }

    #[test]
    fn a_clicked_target_flashes_for_a_moment() {
        let target = HoverTarget::Wood(3);
        let clicked = JustClicked(Some((target, 2.0)));
        assert_eq!(clicked.flashing(2.0 + FLASH / 2.0), Some(target));
        assert_eq!(clicked.flashing(2.0 + FLASH), None);
        assert_eq!(JustClicked::default().flashing(0.0), None);
    }

    #[test]
    fn brackets_stand_in_the_corners_the_second_box_one_pixel_out() {
        let sprite = Rect::new(100.0, 50.0, 120.0, 90.0);
        assert_eq!(
            corner(sprite, 0, (false, false), 1.0),
            Vec2::new(99.0, 49.0)
        );
        assert_eq!(
            corner(sprite, 1, (false, false), 1.0),
            Vec2::new(98.0, 48.0)
        );
        // The bottom right one ends 1 px (at twice the size, 2) past the sprite.
        assert_eq!(corner(sprite, 0, (true, true), 2.0), Vec2::new(110.0, 80.0));
    }
}
