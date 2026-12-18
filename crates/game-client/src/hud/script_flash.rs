//! The panel buttons a level's script flashes (`FLASH_BUTTON`, game_core::script_ui): a blinking outline round
//! each, in both panel looks.

use super::build::{BuildTile, Tile as BuildSlotTile, player_tiles};
use super::minimap::MinimapWindow;
use super::panel::{ShamanPreview, TabButton};
use super::spells::{Tile, player_book};
use crate::world::CurrentMap;
use bevy::prelude::*;
use game_core::map::GameMap;
use game_core::script_ui::{FlashTarget, PanelPage};

/// One blink: shown for the first half.
const BLINK_SECS: f32 = 0.6;
const COLOUR: Color = Color::srgb(1.0, 0.95, 0.4);

pub struct ScriptFlashPlugin;

impl Plugin for ScriptFlashPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, flash);
    }
}

/// The tab button (`ActiveTab` index) showing `page`.
pub fn page_tab(page: PanelPage) -> usize {
    match page {
        PanelPage::Spells => super::panel::SPELLS_TAB,
        PanelPage::Buildings => super::build::BUILD_TAB,
        PanelPage::Followers => super::stats::TAB,
    }
}

/// Whether a flashing button is lit `secs` into the game.
fn lit(secs: f32) -> bool {
    secs.rem_euclid(BLINK_SECS) < BLINK_SECS / 2.0
}

/// What on the panel the flashing `targets` light up: building and spell tiles by what they show.
fn wanted(map: &GameMap, targets: &[FlashTarget], button: Button) -> bool {
    targets.iter().any(|t| match (*t, button) {
        (FlashTarget::Building(kind), Button::Build(i)) => {
            matches!(player_tiles(map).get(i), Some(BuildSlotTile::Slot(s)) if s.kind == kind)
        }
        (FlashTarget::Spell(kind), Button::Spell(i)) => player_book(map)
            .slots
            .get(i)
            .is_some_and(|s| s.kind == kind),
        (FlashTarget::Tab(page), Button::Tab(i)) => page_tab(page) == i,
        (FlashTarget::Shaman, Button::Shaman) | (FlashTarget::Map, Button::Map) => true,
        _ => false,
    })
}

#[derive(Clone, Copy)]
enum Button {
    Build(usize),
    Spell(usize),
    Tab(usize),
    Shaman,
    Map,
}

#[allow(clippy::type_complexity)]
fn flash(
    mut commands: Commands,
    map: Res<CurrentMap>,
    time: Res<Time>,
    buttons: Query<
        (
            Entity,
            Option<&BuildTile>,
            Option<&Tile>,
            Option<&TabButton>,
            Has<ShamanPreview>,
            Has<MinimapWindow>,
            Has<Outline>,
        ),
        Or<(
            With<BuildTile>,
            With<Tile>,
            With<TabButton>,
            With<ShamanPreview>,
            With<MinimapWindow>,
        )>,
    >,
) {
    let targets = map.0.script_ui.flash_targets();
    let on = !targets.is_empty() && lit(time.elapsed_secs());
    for (entity, build, spell, tab, shaman, minimap, outlined) in &buttons {
        let button = match (build, spell, tab) {
            (Some(b), _, _) => Button::Build(b.0),
            (_, Some(s), _) => Button::Spell(s.0),
            (_, _, Some(t)) => Button::Tab(t.0),
            _ if shaman => Button::Shaman,
            _ if minimap => Button::Map,
            _ => continue,
        };
        let show = on && wanted(&map.0, &targets, button);
        if show && !outlined {
            commands
                .entity(entity)
                .insert(Outline::new(px(3), px(1), COLOUR));
        } else if !show && outlined {
            commands.entity(entity).remove::<Outline>();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::building::BuildingKind;
    use game_core::spell_book::SpellKind;

    #[test]
    fn a_flash_lights_the_hut_tile_the_shaman_and_the_tab_of_its_page() {
        let map = GameMap::sandbox_buildings();
        let hut = player_tiles(&map)
            .iter()
            .position(
                |t| matches!(t, BuildSlotTile::Slot(s) if s.kind == BuildingKind::Hut { size: 1 }),
            )
            .unwrap();
        let targets = [
            FlashTarget::Building(BuildingKind::Hut { size: 1 }),
            FlashTarget::Shaman,
            FlashTarget::Tab(PanelPage::Buildings),
        ];
        assert!(wanted(&map, &targets, Button::Build(hut)));
        assert!(!wanted(&map, &targets, Button::Build(hut + 1)));
        assert!(wanted(&map, &targets, Button::Shaman));
        assert!(wanted(
            &map,
            &targets,
            Button::Tab(super::super::build::BUILD_TAB)
        ));
        assert!(!wanted(&map, &targets, Button::Map));
        let blast = player_book(&map)
            .slots
            .iter()
            .position(|s| s.kind == SpellKind::Blast)
            .unwrap();
        assert!(wanted(
            &map,
            &[FlashTarget::Spell(SpellKind::Blast)],
            Button::Spell(blast)
        ));
    }

    #[test]
    fn it_blinks() {
        assert!(lit(0.1) && !lit(0.4) && lit(0.7));
    }
}
