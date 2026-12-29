//! The interface's font: Fira Mono whole, in place of Bevy's own cut of it, which has no accented letter
//! (assets/CREDITS.md).

use bevy::prelude::*;

const FONT: &[u8] = include_bytes!("../../../assets/fonts/FiraMono-Regular.ttf");

pub struct FontsPlugin;

impl Plugin for FontsPlugin {
    fn build(&self, app: &mut App) {
        let mut fonts = app.world_mut().resource_mut::<Assets<Font>>();
        if let Err(e) = fonts.insert(AssetId::default(), Font::from_bytes(FONT.to_vec())) {
            warn!("font: {e}");
        }
    }
}
