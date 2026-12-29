//! What the cursor says a click would do on the thing under it: unmask a spy, or send the selected people round one of
//! the player's camp fires.

use crate::hover::{HoverTarget, Hovered};
use crate::units::{PLAYER, selection::Selection, spy::hinted_spy};
use crate::virtual_cursor::CursorLook;
use crate::world::CurrentMap;
use bevy::prelude::*;
use game_core::map::GameMap;
use game_core::unit::UnitId;

pub struct HoverCursorPlugin;

impl Plugin for HoverCursorPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, hint_cursor.in_set(crate::menu::Gameplay));
    }
}

/// The look over `hovered` with `selected` units, the plain arrow when a click there does nothing special.
fn hint(map: &GameMap, hovered: Option<HoverTarget>, selected: &[UnitId]) -> CursorLook {
    match hovered {
        Some(HoverTarget::Campfire(fire)) if !map.gather(PLAYER, selected, fire).is_empty() => {
            CursorLook::Gather
        }
        _ if hinted_spy(map, hovered, PLAYER).is_some() => CursorLook::RevealSpy,
        _ => CursorLook::Arrow,
    }
}

/// Shows `hint`, never over another look (a spell, a plan).
fn hint_cursor(
    map: Res<CurrentMap>,
    hovered: Res<Hovered>,
    selection: Res<Selection>,
    mut look: ResMut<CursorLook>,
) {
    if matches!(
        *look,
        CursorLook::Arrow | CursorLook::RevealSpy | CursorLook::Gather
    ) {
        look.set_if_neq(hint(&map.0, hovered.0, &selection.units));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::campfire::Campfire;
    use game_core::tribes::TribeId;

    #[test]
    fn a_camp_fire_shows_it_gathers_the_selected_people_only() {
        let mut map = GameMap::sandbox_units();
        map.campfires = [(1, PLAYER), (2, TribeId::Red)]
            .map(|(id, owner)| Campfire::new(id, owner, (40 + id as i32, 40)))
            .into();
        let of = |tribe: TribeId| map.units.iter().find(|u| u.owner == tribe).unwrap().id;
        let (own, red) = (of(PLAYER), of(TribeId::Red));
        let look =
            |fire, selected: &[UnitId]| hint(&map, Some(HoverTarget::Campfire(fire)), selected);
        assert_eq!(look(1, &[own]), CursorLook::Gather);
        assert_eq!(look(1, &[]), CursorLook::Arrow, "no one to send");
        assert_eq!(look(1, &[red]), CursorLook::Arrow);
        assert_eq!(look(2, &[own]), CursorLook::Arrow, "not the player's fire");
        assert_eq!(hint(&map, None, &[own]), CursorLook::Arrow);
    }
}
