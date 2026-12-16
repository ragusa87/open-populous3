//! Keys and mouse to `NavInput`s, for whichever look draws the menus.

use super::bevy_view::MenuItem;
use super::nav::{MenuNav, NavInput};
use super::pages::Page;
use super::{AppState, GameSetup, MenuOut, MenuSystems, apply};
use crate::audio::{PlaySound, SoundCue};
use crate::ui_button::Interaction;
use bevy::prelude::*;

pub struct MenuInputPlugin;

impl Plugin for MenuInputPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            menu_input
                .before(crate::virtual_cursor::toggle_capture)
                .after(super::refresh_context)
                .in_set(MenuSystems)
                .run_if(in_state(AppState::Menu).or_else(in_state(AppState::Paused))),
        );
    }
}

/// The navigation keys pressed this frame, in a fixed order. While a name is typed, letters are text: only the
/// arrows and Enter move and pick (Esc ends the typing as Back).
pub fn key_inputs(pressed: impl Fn(KeyCode) -> bool, typing: bool) -> Vec<NavInput> {
    let any = |keys: &[KeyCode]| keys.iter().any(|&k| pressed(k));
    let (up, down, left, right): (&[KeyCode], &[KeyCode], &[KeyCode], &[KeyCode]) = if typing {
        (&[KeyCode::ArrowUp], &[KeyCode::ArrowDown], &[], &[])
    } else {
        (
            &[KeyCode::ArrowUp, KeyCode::KeyW],
            &[KeyCode::ArrowDown, KeyCode::KeyS],
            &[KeyCode::ArrowLeft, KeyCode::KeyA],
            &[KeyCode::ArrowRight, KeyCode::KeyD],
        )
    };
    let activate: &[KeyCode] = if typing {
        &[KeyCode::Enter, KeyCode::NumpadEnter]
    } else {
        &[KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Space]
    };
    [
        (up, NavInput::Up),
        (down, NavInput::Down),
        (left, NavInput::Left),
        (right, NavInput::Right),
        (activate, NavInput::Activate),
        (&[KeyCode::Escape][..], NavInput::Back),
    ]
    .into_iter()
    .filter(|(keys, _)| any(keys))
    .map(|(_, input)| input)
    .collect()
}

/// Every input of the frame, keys first, then the mouse (mouse mode only on a real move, not when entries are
/// rebuilt under a still pointer); stops at the first that leads out of the menu.
#[allow(clippy::too_many_arguments)]
pub(super) fn menu_input(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    items: Query<(&Interaction, &MenuItem)>,
    changed: Query<(&Interaction, &MenuItem), Changed<Interaction>>,
    mut moved: MessageReader<CursorMoved>,
    mut nav: ResMut<MenuNav>,
    mut game: GameSetup,
    mut state: ResMut<NextState<AppState>>,
    mut out: MenuOut,
    mut sounds: MessageWriter<PlaySound>,
    look: Res<super::original_view::OriginalLook>,
) {
    let typing = nav.page() == Page::NameSave;
    let mut inputs = key_inputs(|k| keys.just_pressed(k), typing);
    if !typing && keys.just_pressed(KeyCode::Backspace) && nav.depth() > 1 {
        inputs.push(NavInput::Back);
    }
    if !typing {
        inputs.extend(
            [(KeyCode::KeyY, true), (KeyCode::KeyN, false)]
                .into_iter()
                .filter(|&(k, _)| keys.just_pressed(k))
                .map(|(_, yes)| NavInput::Answer(yes)),
        );
    }
    let hovered = items
        .iter()
        .find(|(i, _)| **i != Interaction::None)
        .map(|(_, item)| item.0);
    if moved.read().count() > 0 {
        inputs.push(NavInput::Hover(hovered));
    }
    if let Some(i) = changed
        .iter()
        .find(|(i, _)| **i == Interaction::Pressed)
        .map(|(_, item)| item.0)
    {
        inputs.push(NavInput::Click(i));
    }
    if let Some(i) = hovered.filter(|_| buttons.just_pressed(MouseButton::Right)) {
        inputs.push(NavInput::RightClick(i));
    }
    for input in inputs {
        if matches!(input, NavInput::Activate | NavInput::Click(_)) && !look.draws(nav.page()) {
            sounds.write(PlaySound::flat(SoundCue::Click));
        }
        let depth = nav.depth();
        let outcome = nav.input(input);
        if input == NavInput::Back && (outcome.is_some() || nav.depth() != depth) {
            keys.clear_just_pressed(KeyCode::Escape);
        }
        let leaves = outcome.is_some();
        apply(outcome, &mut game, &mut nav, &mut state, &mut out);
        if leaves {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_map_to_inputs_letters_only_when_not_typing() {
        let pressed = |keys: &'static [KeyCode]| move |k| keys.contains(&k);
        assert_eq!(
            key_inputs(pressed(&[KeyCode::KeyS, KeyCode::Enter]), false),
            [NavInput::Down, NavInput::Activate]
        );
        assert_eq!(
            key_inputs(
                pressed(&[KeyCode::KeyS, KeyCode::KeyD, KeyCode::Space]),
                true
            ),
            [],
            "letters and space are text"
        );
        assert_eq!(
            key_inputs(pressed(&[KeyCode::ArrowLeft, KeyCode::Escape]), false),
            [NavInput::Left, NavInput::Back]
        );
        assert_eq!(
            key_inputs(pressed(&[KeyCode::Escape]), true),
            [NavInput::Back]
        );
    }
}
