//! Clickable UI nodes. Bevy 0.20 deprecates `ui::Interaction` and its focus system; this keeps the same three
//! states, driven by picking's `Hovered` and the left mouse button, with the old rules: a press starts only over
//! the node and holds until the button is released, wherever the pointer goes.

use bevy::picking::PickingSystems;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;

#[derive(Component, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[require(Hovered)]
pub enum Interaction {
    #[default]
    None,
    Hovered,
    Pressed,
}

pub fn button() -> impl Bundle {
    Interaction::None
}

pub fn next(
    current: Interaction,
    hovered: bool,
    just_pressed: bool,
    just_released: bool,
) -> Interaction {
    let held = current == Interaction::Pressed && !just_released;
    match (hovered, just_pressed, held) {
        (true, true, _) | (_, _, true) => Interaction::Pressed,
        (true, false, false) => Interaction::Hovered,
        (false, _, false) => Interaction::None,
    }
}

/// Works out every button's `Interaction`.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct ButtonSystems;

pub struct UiButtonPlugin;

impl Plugin for UiButtonPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            PreUpdate,
            update.in_set(ButtonSystems).after(PickingSystems::Last),
        );
    }
}

fn update(mouse: Res<ButtonInput<MouseButton>>, mut nodes: Query<(&Hovered, &mut Interaction)>) {
    let (pressed, released) = (
        mouse.just_pressed(MouseButton::Left),
        mouse.just_released(MouseButton::Left),
    );
    for (hovered, mut interaction) in &mut nodes {
        let state = next(*interaction, hovered.get(), pressed, released);
        interaction.set_if_neq(state);
    }
}

#[cfg(test)]
mod tests {
    use super::Interaction as I;
    use super::*;

    #[test]
    fn hover_follows_the_pointer() {
        assert_eq!(next(I::None, true, false, false), I::Hovered);
        assert_eq!(next(I::Hovered, false, false, false), I::None);
    }

    #[test]
    fn press_starts_only_over_the_node() {
        assert_eq!(next(I::Hovered, true, true, false), I::Pressed);
        assert_eq!(next(I::None, false, true, false), I::None);
    }

    #[test]
    fn press_holds_off_the_node_until_released() {
        assert_eq!(next(I::Pressed, false, false, false), I::Pressed);
        assert_eq!(next(I::Pressed, false, false, true), I::None);
        assert_eq!(next(I::Pressed, true, false, true), I::Hovered);
    }

    #[test]
    fn a_node_requires_hovered() {
        let mut world = World::new();
        let e = world.spawn(button()).id();
        assert_eq!(world.get::<Hovered>(e), Some(&Hovered(false)));
    }
}
