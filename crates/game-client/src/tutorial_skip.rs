//! Dev: `TUTORIAL_AT=blast` starts the tutorial at its Blast lesson (`GameMap::skip_tutorial_to_blast`), the
//! camera on the shaman, to play that lesson without the ones before it.

use crate::camera::CameraRig;
use crate::levels::LevelKind;
use crate::world::{CurrentMap, LevelList, TerrainDirty};
use bevy::prelude::*;

pub struct TutorialSkipPlugin;

impl Plugin for TutorialSkipPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            skip.after(crate::camera::frame_new_map)
                .run_if(resource_changed::<LevelList>),
        );
    }
}

/// Where `TUTORIAL_AT` asks the tutorial to start, when it is the tutorial just started.
fn lesson(at: Option<&str>, level: Option<LevelKind>, now: game_core::time::Tick) -> Option<&str> {
    at.filter(|_| {
        matches!(level, Some(LevelKind::Tutorial(_))) && now == game_core::time::Tick::ZERO
    })
}

fn skip(
    mut map: ResMut<CurrentMap>,
    levels: Res<LevelList>,
    mut rig: ResMut<CameraRig>,
    mut dirty: ResMut<TerrainDirty>,
) {
    let at = std::env::var("TUTORIAL_AT").ok();
    let level = levels
        .files
        .get(levels.index)
        .filter(|_| levels.original_files)
        .map(|f| crate::levels::kind(f));
    if lesson(at.as_deref(), level, map.0.now) != Some("blast") {
        return;
    }
    let Some(_) = map.0.skip_tutorial_to_blast() else {
        warn!("TUTORIAL_AT=blast: no Blast lesson on this map");
        return;
    };
    dirty.0 = true;
    rig.close_globe(true);
    if let Some(s) = map.0.shaman_of(crate::units::PLAYER) {
        rig.look_at_cell(((s.x / 512) as i32, (s.z / 512) as i32));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::time::Tick;

    #[test]
    fn only_a_tutorial_just_started_skips() {
        assert_eq!(
            lesson(Some("blast"), Some(LevelKind::Tutorial(1)), Tick::ZERO),
            Some("blast")
        );
        assert_eq!(
            lesson(
                Some("blast"),
                Some(LevelKind::Tutorial(1)),
                Tick::from_wire(3)
            ),
            None,
            "a save of it"
        );
        assert_eq!(
            lesson(Some("blast"), Some(LevelKind::Campaign(1)), Tick::ZERO),
            None
        );
        assert_eq!(lesson(None, Some(LevelKind::Tutorial(1)), Tick::ZERO), None);
    }
}
