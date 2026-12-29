//! The level status screen (ui-and-editor.md "Status screen"; rev/ui.md "Player input: the keymap and HUD clicks"):
//! `S` (`Shortcut::Status`) opens it during play, pausing the game, and the next key press closes it; not in the
//! tutorial. What it shows is ours (the original's contents are not traced): the time played and the player's own
//! tribe's people, built buildings and mana; every tribe's only once the game is over, in the end dialog.

use crate::game_speed::GameSpeed;
use crate::keymap::{Shortcut, Shortcuts};
use crate::menu::{DIM, HIGHLIGHT, ITEM, TEXT};
use crate::texts::{t, t_name, t_with, translated};
use crate::units::SimClock;
use crate::world::CurrentMap;
use bevy::prelude::*;
use game_core::building::Stage;
use game_core::map::GameMap;
use game_core::time::TICKS_PER_SECOND;
use game_core::tribes::TribeId;

/// One tribe's line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatusRow {
    pub tribe: TribeId,
    pub people: u16,
    pub buildings: usize,
    pub mana: u32,
    /// Other tribes' people it killed, however.
    pub kills: u32,
    pub fights_won: u32,
    /// Buildings that burnt down from a fire it lit.
    pub burnt: u32,
}

/// Every tribe of the game, in owner order.
pub fn status_rows(map: &GameMap) -> Vec<StatusRow> {
    map.tribes
        .all()
        .map(|tribe| StatusRow {
            tribe,
            people: map.headcount(tribe).total(),
            buildings: map
                .buildings
                .iter()
                .filter(|b| b.owner == tribe && b.stage() == Stage::Built)
                .count(),
            mana: map.mana_held(tribe).0,
            kills: map
                .tribes
                .all()
                .filter(|&victim| victim != tribe)
                .map(|victim| map.kills[tribe.as_usize()][victim.as_usize()])
                .sum(),
            fights_won: map.melee_wins[tribe.as_usize()],
            burnt: map.fires_put_out[tribe.as_usize()],
        })
        .collect()
}

/// The rows a player may see: only their own tribe's while the game goes on, every tribe's once it is over (the end
/// dialog, `game_end.rs`), so the screen tells nothing about the others during play [ours].
pub fn visible_rows(rows: Vec<StatusRow>, local: TribeId, over: bool) -> Vec<StatusRow> {
    rows.into_iter()
        .filter(|r| over || r.tribe == local)
        .collect()
}

/// `ticks` of play as minutes and seconds ("12:05"), hours first past the hour.
pub fn played(ticks: u32) -> String {
    let secs = ticks / TICKS_PER_SECOND;
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// The screen's text.
pub fn status_text(ticks: u32, rows: &[StatusRow]) -> String {
    let mut out = t_with("time-played", [("time", played(ticks).into())]) + "\n\n";
    let mut table = vec![[
        t("status-tribe").to_string(),
        t("status-people").to_string(),
        t("status-buildings").to_string(),
        t("status-mana").to_string(),
        t("status-kills").to_string(),
        t("status-fights").to_string(),
        t("status-burnt").to_string(),
    ]];
    table.extend(rows.iter().map(|r| {
        [
            t_name(&r.tribe.to_string()).to_string(),
            r.people.to_string(),
            r.buildings.to_string(),
            r.mana.to_string(),
            r.kills.to_string(),
            r.fights_won.to_string(),
            r.burnt.to_string(),
        ]
    }));
    // Each column as wide as its longest text, whatever the language.
    let widths: [usize; 7] = std::array::from_fn(|c| {
        let longest = table.iter().map(|line| line[c].chars().count()).max();
        longest.unwrap_or(0).max(6)
    });
    for line in &table {
        let cells: Vec<String> = std::iter::zip(line, widths)
            .enumerate()
            .map(|(c, (text, w))| match c {
                0 => format!("{text:<w$}"),
                _ => format!("{text:>w$}"),
            })
            .collect();
        out.push_str(&cells.join("  "));
        out.push('\n');
    }
    out
}

/// Open, and whether the game was already paused when it opened (left so on closing).
#[derive(Resource, Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatusScreen {
    pub open: bool,
    was_paused: bool,
    game: u32,
}

#[derive(Component)]
struct StatusRoot;

#[derive(Component)]
struct StatusText;

pub struct StatusScreenPlugin;

impl Plugin for StatusScreenPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<StatusScreen>()
            .add_systems(Startup, spawn_root)
            .add_systems(
                Update,
                (status_keys.in_set(crate::menu::Gameplay), show).chain(),
            );
    }
}

/// `S` opens it (not in the tutorial); while open the next key press closes it. A new game closes it.
fn status_keys(
    keys: Shortcuts,
    codes: Res<ButtonInput<KeyCode>>,
    map: Option<Res<CurrentMap>>,
    clock: Res<SimClock>,
    mut speed: ResMut<GameSpeed>,
    mut screen: ResMut<StatusScreen>,
    mut from_env: Local<bool>,
) {
    if screen.game != clock.game {
        screen.open = false;
        screen.game = clock.game;
    }
    // `STATUS=1` (headless shots): open once, as if S was pressed.
    let env = !*from_env && std::env::var_os("STATUS").is_some();
    *from_env = true;
    if screen.open {
        if codes.get_just_pressed().next().is_some() {
            screen.open = false;
            speed.paused = screen.was_paused;
        }
    } else if (env || keys.just_pressed(Shortcut::Status))
        && map.is_some_and(|m| !m.0.tutorial && m.0.outcome.is_none())
    {
        screen.open = true;
        screen.was_paused = speed.paused;
        speed.paused = true;
    }
}

fn show(
    screen: Res<StatusScreen>,
    state: Res<State<crate::menu::AppState>>,
    map: Option<Res<CurrentMap>>,
    mut root: Query<&mut Visibility, With<StatusRoot>>,
    mut text: Query<&mut Text, With<StatusText>>,
) {
    let open = screen.open && *state.get() == crate::menu::AppState::Playing;
    if let Ok(mut vis) = root.single_mut() {
        let want = if open {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        vis.set_if_neq(want);
    }
    let (true, Some(map)) = (open, map) else {
        return;
    };
    let rows = visible_rows(status_rows(&map.0), crate::units::PLAYER, false);
    let body = status_text(map.0.now.to_wire(), &rows);
    if let Ok(mut t) = text.single_mut()
        && t.0 != body
    {
        t.0 = body;
    }
}

fn spawn_root(mut commands: Commands, overlay: Single<Entity, With<crate::camera::OverlayCamera>>) {
    commands
        .spawn((
            StatusRoot,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(DIM),
            GlobalZIndex(i32::MAX - 20),
            UiTargetCamera(*overlay),
            Visibility::Hidden,
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(10),
                    padding: UiRect::axes(px(24), px(16)),
                    border: UiRect::all(px(2)),
                    ..default()
                },
                BackgroundColor(ITEM),
                BorderColor::all(HIGHLIGHT),
            ))
            .with_children(|panel| {
                panel.spawn((
                    translated("status"),
                    TextFont {
                        font_size: FontSize::Px(28.0),
                        ..default()
                    },
                    TextColor(TEXT),
                ));
                panel.spawn((
                    StatusText,
                    Text::new(""),
                    TextFont {
                        font_size: FontSize::Px(15.0),
                        ..default()
                    },
                    TextColor(TEXT),
                ));
                panel.spawn((
                    translated("any-key-back"),
                    TextFont {
                        font_size: FontSize::Px(12.0),
                        ..default()
                    },
                    TextColor(TEXT.with_alpha(0.7)),
                ));
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn played_is_minutes_and_seconds_then_hours() {
        assert_eq!(played(0), "0:00");
        assert_eq!(played(12 * 65), "1:05");
        assert_eq!(played(12 * 3725), "1:02:05");
    }

    #[test]
    fn rows_count_each_tribes_people_buildings_and_mana() {
        let mut map = GameMap::sandbox_buildings();
        let red = TribeId::Red.as_usize();
        (map.kills[0][red], map.kills[0][0]) = (12, 5);
        (map.melee_wins[0], map.fires_put_out[0]) = (7, 3);
        let rows = status_rows(&map);
        assert_eq!(rows.len(), map.tribes.all().count());
        let blue = &rows[0];
        assert_eq!(blue.tribe, TribeId::Blue);
        assert_eq!(blue.people, map.headcount(TribeId::Blue).total());
        assert_eq!(blue.mana, map.mana_held(TribeId::Blue).0);
        assert_eq!(
            (blue.kills, blue.fights_won, blue.burnt),
            (12, 7, 3),
            "its own people it killed do not count"
        );
        let own = visible_rows(rows.clone(), TribeId::Blue, false);
        assert_eq!(own, vec![blue.clone()], "only the player's own during play");
        assert_eq!(visible_rows(rows.clone(), TribeId::Blue, true), rows);
        let text = status_text(24, &rows);
        assert!(text.starts_with("Time played 0:02\n"));
        assert_eq!(text.lines().count(), 3 + rows.len());
        let wide: Vec<usize> = text.lines().skip(2).map(|l| l.chars().count()).collect();
        assert!(wide.iter().all(|&w| w == wide[0]), "a table: {text}");
    }
}
