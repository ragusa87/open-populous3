//! Our mana bar, on every tab (docs/specs/ui-and-editor.md "Mana"): the mana the tribe holds
//! (`GameMap::mana_held`) written over a bar (`GameMap::mana`, spells.md "Mana") that is not `bank` against
//! `MAX_MANA` (rev/economy.md "The mana bar (HUD)"): `ManaPool::advisor_fraction`, always full with
//! nothing charging, otherwise how well last turn's income kept pace with the charging spell's own pacing
//! estimate. The fill is the tribe's own accent colour (red, blinking, while mana is wasted).

use super::panel::ManaStrip;
use super::style;
use crate::sites::tribe_color;
use crate::texts::t;
use crate::units::PLAYER;
use crate::world::CurrentMap;
use bevy::prelude::*;
use game_core::mana::{Mana, ManaPool};
use game_core::tribes::TribeId;

/// The fill while the bar flashes: mana was wasted.
const WASTED: Color = Color::srgb(0.9, 0.1, 0.05);

#[derive(Component)]
struct AmountText;

#[derive(Component)]
struct Fill;

/// What the strip shows: the mana held, formatted, and the advisor bar's own fill share in percent.
#[derive(Clone, Debug, PartialEq)]
pub struct ManaView {
    pub text: String,
    pub share: f32,
    pub fill_color: Color,
}

pub fn mana_view(pool: &ManaPool, held: Mana, owner: TribeId) -> ManaView {
    ManaView {
        text: format!("{} {}", t("mana"), format_amount(held)),
        share: pool.advisor_fraction() * 100.0,
        fill_color: tribe_color(owner),
    }
}

/// Thousands-grouped, e.g. `12,345`.
fn format_amount(amount: Mana) -> String {
    let digits = amount.0.to_string();
    let grouped: Vec<&str> = digits
        .as_bytes()
        .rchunks(3)
        .rev()
        .map(|c| std::str::from_utf8(c).unwrap())
        .collect();
    grouped.join(",")
}

pub struct ManaPlugin;

impl Plugin for ManaPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostStartup, spawn_strip)
            .add_systems(Update, update_strip);
    }
}

fn spawn_strip(mut commands: Commands, strip: Query<Entity, With<ManaStrip>>) {
    let Ok(strip) = strip.single() else { return };
    commands.entity(strip).with_children(|s| {
        s.spawn((Fill, style::bar_fill(tribe_color(PLAYER))));
        s.spawn((AmountText, style::bar_text()));
    });
}

fn update_strip(
    frame: Res<bevy::diagnostic::FrameCount>,
    map: Res<CurrentMap>,
    mut text: Query<&mut Text, With<AmountText>>,
    mut fill: Query<(&mut Node, &mut BackgroundColor), With<Fill>>,
) {
    let pool = &map.0.tribe_state[PLAYER.as_usize()].mana;
    let flash = super::panel_fills::mana_flashes(pool.wasted, frame.0);
    let view = mana_view(pool, map.0.mana_held(PLAYER), PLAYER);
    for mut t in &mut text {
        if t.0 != view.text {
            t.0.clone_from(&view.text);
        }
    }
    for (mut node, mut color) in &mut fill {
        node.width = percent(view.share);
        color.0 = if flash { WASTED } else { view.fill_color };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_strip_shows_the_mana_held_grouped_by_thousands() {
        let text = |held| mana_view(&ManaPool::default(), Mana(held), TribeId::Blue).text;
        assert_eq!(
            (text(12_345).as_str(), text(0).as_str()),
            ("Mana 12,345", "Mana 0")
        );
    }

    #[test]
    fn the_bar_is_full_with_nothing_charging() {
        assert_eq!(
            mana_view(&ManaPool::default(), Mana(1), TribeId::Blue).share,
            100.0
        );
    }

    #[test]
    fn the_bar_shows_the_advisor_fraction_not_the_bank() {
        let pool = ManaPool {
            advisor_eta: Mana(100),
            received: Mana(50),
            ..ManaPool::default()
        };
        assert!(
            (mana_view(&pool, Mana::ZERO, TribeId::Blue).share - 100.0 * 50.0 / 178.0).abs()
                < 0.001
        );
    }

    #[test]
    fn the_fill_colour_is_the_tribe_s_own_accent() {
        assert_eq!(
            mana_view(&ManaPool::default(), Mana::ZERO, TribeId::Blue).fill_color,
            crate::sites::tribe_color(TribeId::Blue)
        );
        assert_eq!(
            mana_view(&ManaPool::default(), Mana::ZERO, TribeId::Red).fill_color,
            crate::sites::tribe_color(TribeId::Red)
        );
    }
}
