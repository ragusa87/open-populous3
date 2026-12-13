//! What a level's script asks of the human player's screen (ai-scripts.md "Tutorial UI", "Camera"): a camera jump
//! (`ZOOM_TO`), a panel page opened (`TURN_PANEL_ON`), buttons flashing (`FLASH_BUTTON`), the selection dropped
//! (`DESELECT_ALL_BLUE_PEOPLE`). Plain state on `GameMap`, read by the client: a one-off request carries the tick
//! it was made, so the client acts on it once.

use crate::building::BuildingKind;
use crate::message::MessageZoom;
use crate::spell_book::SpellKind;
use crate::time::Tick;

/// A one-off request and the tick it was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Stamped<T> {
    pub at: Tick,
    pub value: T,
}

/// A page of the side panel, as `TURN_PANEL_ON` numbers them: 0 followers, 1 spells, 2 buildings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PanelPage {
    Followers,
    Spells,
    Buildings,
}

impl PanelPage {
    pub fn from_script(n: i32) -> Option<PanelPage> {
        match n {
            0 => Some(PanelPage::Followers),
            1 => Some(PanelPage::Spells),
            2 => Some(PanelPage::Buildings),
            _ => None,
        }
    }
}

/// A button `FLASH_BUTTON` names (ai-scripts.md "Tutorial UI").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlashTarget {
    Building(BuildingKind),
    Tab(PanelPage),
    Shaman,
    Spell(SpellKind),
    Map,
}

impl FlashTarget {
    /// Buildings 0-7 in the panel's order (8, the guard post, has no button here), 13-15 the spells, buildings and
    /// followers tabs, 16 the shaman, 18-35 the spells by model 2-19 [guess: the spec gives the range only], 38 the
    /// map.
    pub fn from_index(i: u8) -> Option<FlashTarget> {
        match i {
            0..=7 => Some(FlashTarget::Building(
                crate::build_book::BUILDABLE[i as usize],
            )),
            13 => Some(FlashTarget::Tab(PanelPage::Spells)),
            14 => Some(FlashTarget::Tab(PanelPage::Buildings)),
            15 => Some(FlashTarget::Tab(PanelPage::Followers)),
            16 => Some(FlashTarget::Shaman),
            18..=35 => SpellKind::from_model(i - 16).map(FlashTarget::Spell),
            38 => Some(FlashTarget::Map),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ScriptUi {
    pub zoom: Option<Stamped<MessageZoom>>,
    pub panel: Option<Stamped<PanelPage>>,
    pub deselect: Option<Tick>,
    /// `FLASH_BUTTON` indexes switched on, bit `i` for button `i` (0-63).
    pub flashing: u64,
}

impl ScriptUi {
    pub fn flash(&mut self, button: i32, on: bool) {
        let Ok(i) = u32::try_from(button) else { return };
        let Some(bit) = 1u64.checked_shl(i) else {
            return;
        };
        if on {
            self.flashing |= bit
        } else {
            self.flashing &= !bit
        }
    }

    /// The buttons flashing now that this panel has.
    pub fn flash_targets(&self) -> Vec<FlashTarget> {
        (0..64u8)
            .filter(|&i| self.flashing & (1 << i) != 0)
            .filter_map(FlashTarget::from_index)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flash_indexes_name_the_panels_buttons() {
        assert_eq!(
            FlashTarget::from_index(0),
            Some(FlashTarget::Building(BuildingKind::Hut { size: 1 }))
        );
        assert_eq!(
            FlashTarget::from_index(7),
            Some(FlashTarget::Building(BuildingKind::AirshipHut))
        );
        assert_eq!(FlashTarget::from_index(8), None, "the guard post");
        assert_eq!(
            FlashTarget::from_index(15),
            Some(FlashTarget::Tab(PanelPage::Followers))
        );
        assert_eq!(FlashTarget::from_index(16), Some(FlashTarget::Shaman));
        assert_eq!(
            FlashTarget::from_index(18),
            Some(FlashTarget::Spell(SpellKind::Blast))
        );
        assert_eq!(
            FlashTarget::from_index(19),
            Some(FlashTarget::Spell(SpellKind::Lightning))
        );
        assert_eq!(FlashTarget::from_index(38), Some(FlashTarget::Map));
    }

    #[test]
    fn flash_switches_one_button_on_and_off() {
        let mut ui = ScriptUi::default();
        ui.flash(0, true);
        ui.flash(16, true);
        ui.flash(99, true);
        ui.flash(-1, true);
        assert_eq!(
            ui.flash_targets(),
            vec![
                FlashTarget::Building(BuildingKind::Hut { size: 1 }),
                FlashTarget::Shaman
            ]
        );
        ui.flash(0, false);
        assert_eq!(ui.flash_targets(), vec![FlashTarget::Shaman]);
    }
}
