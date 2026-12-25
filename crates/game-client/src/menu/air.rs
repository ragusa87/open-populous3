//! What floats in front of the main menu's scene: motes rising in the light, leaves falling from the tree. Their
//! motion is pure, in the picture's pixels (`scene_motion::SIZE`); each is a small UI node over the scene.

use super::scene::{MenuScene, SceneClock};
use super::scene_motion::{Layer, Rng, SIZE, cover_scale};
use bevy::prelude::*;
use bevy::ui::UiTransform;

const MOTES: usize = 45;
const LEAVES: usize = 6;
const MOTE: Color = Color::srgb(1.0, 0.875, 0.604);
const LEAF_COLOURS: [Color; 2] = [
    Color::srgb(0.435, 0.416, 0.173),
    Color::srgb(0.627, 0.478, 0.208),
];

#[derive(Component, Clone, Debug, PartialEq)]
pub(super) enum Drifter {
    Mote {
        at: Vec2,
        radius: f32,
        rise: f32,
        phase: f32,
        age: f32,
        life: f32,
    },
    Leaf {
        at: Vec2,
        size: f32,
        fall: f32,
        phase: f32,
        colour: usize,
    },
}

/// How a drifter is drawn: its size before `stretch` and `turn` (radians), its colour.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Drawn {
    at: Vec2,
    size: Vec2,
    turn: f32,
    stretch: f32,
    colour: Color,
}

impl Drifter {
    /// A new mote: anywhere and any age when the scene opens, else low and just born.
    fn mote(rng: &mut Rng, opening: bool) -> Self {
        Drifter::Mote {
            at: Vec2::new(
                rng.between(420.0, 1320.0),
                rng.between(if opening { 150.0 } else { 560.0 }, SIZE.y),
            ),
            radius: rng.between(0.7, 2.1),
            rise: rng.between(6.0, 20.0),
            phase: rng.between(0.0, 6.3),
            age: if opening { rng.between(0.0, 8.0) } else { 0.0 },
            life: rng.between(9.0, 18.0),
        }
    }

    /// A new leaf: anywhere when the scene opens, else up in the tree.
    fn leaf(rng: &mut Rng, opening: bool) -> Self {
        let (top, bottom) = if opening {
            (40.0, SIZE.y)
        } else {
            (20.0, 80.0)
        };
        Drifter::Leaf {
            at: Vec2::new(rng.between(300.0, 830.0), rng.between(top, bottom)),
            size: rng.between(3.0, 6.0),
            fall: rng.between(24.0, 46.0),
            phase: rng.between(0.0, 6.3),
            colour: usize::from(rng.between(0.0, 1.0) < 0.5),
        }
    }

    /// `dt` seconds on; one that faded or fell out of the picture starts again.
    fn step(&mut self, dt: f32, time: f32, rng: &mut Rng) {
        match self {
            Drifter::Mote {
                at,
                rise,
                phase,
                age,
                life,
                ..
            } => {
                *age += dt;
                at.y -= *rise * dt;
                at.x += (time * 0.6 + *phase).sin() * 9.0 * dt;
                if *age >= *life {
                    *self = Drifter::mote(rng, false);
                }
            }
            Drifter::Leaf {
                at, fall, phase, ..
            } => {
                at.y += *fall * dt;
                at.x += (14.0 + (time * 1.3 + *phase).sin() * 34.0) * dt;
                if at.y >= SIZE.y + 20.0 {
                    *self = Drifter::leaf(rng, false);
                }
            }
        }
    }

    fn drawn(&self, time: f32) -> Drawn {
        match *self {
            Drifter::Mote {
                at,
                radius,
                phase,
                age,
                life,
                ..
            } => {
                let fade = (std::f32::consts::PI * (age / life).clamp(0.0, 1.0)).sin();
                Drawn {
                    at,
                    size: Vec2::splat(2.0 * radius),
                    turn: 0.0,
                    stretch: 1.0,
                    colour: MOTE.with_alpha(fade * (0.45 + 0.3 * (time * 2.0 + phase).sin())),
                }
            }
            Drifter::Leaf {
                at,
                size,
                phase,
                colour,
                ..
            } => Drawn {
                at,
                size: Vec2::new(2.0, 1.1) * size,
                turn: (time * 1.3 + phase).sin() * 1.1 + phase,
                stretch: 0.35 + 0.3 * (time * 2.1 + phase).sin(),
                colour: LEAF_COLOURS[colour].with_alpha(0.85),
            },
        }
    }
}

pub(super) fn spawn(scene: &mut ChildSpawnerCommands, rng: &mut Rng) {
    let motes: Vec<_> = (0..MOTES).map(|_| Drifter::mote(rng, true)).collect();
    let leaves: Vec<_> = (0..LEAVES).map(|_| Drifter::leaf(rng, true)).collect();
    for drifter in motes.into_iter().chain(leaves) {
        scene.spawn((
            drifter,
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                top: px(0),
                border_radius: BorderRadius::MAX,
                ..default()
            },
            UiTransform::IDENTITY,
            BackgroundColor(Color::NONE),
        ));
    }
}

pub(super) fn drift(
    time: Res<Time>,
    mut clock: ResMut<SceneClock>,
    scene: Single<&ComputedNode, With<MenuScene>>,
    mut drifters: Query<(
        &mut Drifter,
        &mut Node,
        &mut UiTransform,
        &mut BackgroundColor,
    )>,
) {
    let window = scene.size() * scene.inverse_scale_factor();
    let scale = cover_scale(window);
    let (now, pose) = (clock.0.time, clock.0.pose(Layer::Air));
    for (mut drifter, mut node, mut transform, mut fill) in &mut drifters {
        drifter.step(time.delta_secs().min(0.05), now, &mut clock.0.rng);
        let d = drifter.drawn(now);
        let size = d.size * scale;
        let at = window / 2.0 + (pose.transform_point2(d.at) - SIZE / 2.0) * scale - size / 2.0;
        if (node.width, node.height) != (px(size.x), px(size.y)) {
            (node.width, node.height) = (px(size.x), px(size.y));
        }
        *transform = UiTransform {
            translation: Val2::px(at.x, at.y),
            scale: Vec2::new(1.0, d.stretch),
            rotation: Rot2::radians(d.turn),
        };
        fill.0 = d.colour;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(mut d: Drifter, secs: f32) -> Vec<Drifter> {
        let mut rng = Rng(3);
        (0..(secs * 20.0) as u32)
            .map(|i| {
                d.step(0.05, i as f32 * 0.05, &mut rng);
                d.clone()
            })
            .collect()
    }

    #[test]
    fn leaves_fall_and_start_again_from_the_tree() {
        let y = |d: &Drifter| match d {
            Drifter::Leaf { at, .. } => at.y,
            _ => unreachable!(),
        };
        let path = run(Drifter::leaf(&mut Rng(1), false), 60.0);
        assert!(path.iter().all(|d| y(d) < SIZE.y + 20.0));
        assert!(
            path.windows(2).any(|w| y(&w[1]) < y(&w[0]) - 500.0),
            "one that fell out is back at the top"
        );
    }

    #[test]
    fn motes_are_born_and_die_unseen() {
        let mut mote = Drifter::mote(&mut Rng(1), false);
        assert_eq!(mote.drawn(0.0).colour.alpha(), 0.0);
        if let Drifter::Mote { age, life, .. } = &mut mote {
            *age = *life / 2.0;
        }
        assert!(mote.drawn(0.0).colour.alpha() > 0.1);
        for d in run(mote, 60.0) {
            let alpha = d.drawn(1.0).colour.alpha();
            assert!((0.0..=0.8).contains(&alpha));
        }
    }
}
