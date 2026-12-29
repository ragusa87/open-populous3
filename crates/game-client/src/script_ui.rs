//! A level script's requests to the player's screen (game_core::script_ui): `ZOOM_TO` flies the camera, `TURN_PANEL_ON`
//! opens a panel page, `DESELECT_ALL_BLUE_PEOPLE` drops the selection. Each request is acted on once, the first frame
//! it is seen; the flashing buttons are `hud::script_flash`.

use crate::camera::CameraRig;
use crate::hud::ActiveTab;
use crate::units::selection::Selection;
use crate::world::CurrentMap;
use bevy::prelude::*;
use game_core::message::MessageZoom;
use game_core::script_ui::{PanelPage, Stamped};
use game_core::time::Tick;

pub struct ScriptUiPlugin;

impl Plugin for ScriptUiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (zoom, panel, deselect).in_set(crate::menu::Gameplay),
        );
    }
}

/// Whether `now` is a request not acted on yet, remembering it in `seen`.
fn fresh<T: PartialEq + Copy>(now: Option<T>, seen: &mut Option<T>) -> Option<T> {
    let new = now.filter(|n| seen.as_ref() != Some(n));
    if new.is_some() {
        *seen = now;
    }
    new
}

/// Where a script zoom, or a message's, puts the camera's focus, in cells.
pub fn zoom_focus(zoom: MessageZoom) -> Vec2 {
    Vec2::new(zoom.at.0 as f32, zoom.at.1 as f32) / pop3_format::WORLD_UNITS_PER_CELL as f32
}

/// The camera's render yaw for a script's angle, read like the other angles of the scripts (a flyby's, the start
/// camera's).
pub fn zoom_yaw(zoom: MessageZoom) -> f32 {
    crate::nature::angle_yaw(zoom.angle).render()
}

fn zoom(
    map: Res<CurrentMap>,
    mut rig: ResMut<CameraRig>,
    mut seen: Local<Option<Stamped<MessageZoom>>>,
) {
    if let Some(z) = fresh(map.0.script_ui.zoom, &mut seen) {
        rig.fly_to_view(zoom_focus(z.value), zoom_yaw(z.value));
    }
}

fn panel(
    map: Res<CurrentMap>,
    mut tab: ResMut<ActiveTab>,
    mut seen: Local<Option<Stamped<PanelPage>>>,
) {
    if let Some(p) = fresh(map.0.script_ui.panel, &mut seen) {
        tab.set_if_neq(ActiveTab(crate::hud::script_flash::page_tab(p.value)));
    }
}

fn deselect(map: Res<CurrentMap>, mut selection: ResMut<Selection>, mut seen: Local<Option<Tick>>) {
    if fresh(map.0.script_ui.deselect, &mut seen).is_some() {
        selection.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_is_acted_on_once() {
        let mut seen = None;
        assert_eq!(fresh(None::<u32>, &mut seen), None);
        assert_eq!(fresh(Some(3), &mut seen), Some(3));
        assert_eq!(fresh(Some(3), &mut seen), None);
        assert_eq!(fresh(Some(4), &mut seen), Some(4));
    }

    #[test]
    fn a_zoom_flies_to_its_point_in_cells() {
        assert_eq!(
            zoom_focus(MessageZoom {
                at: (41 * 256, 81 * 256),
                angle: 0
            }),
            Vec2::new(20.5, 40.5)
        );
    }
}
