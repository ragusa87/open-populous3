//! The original panel's tooltips (rev/ui.md "Side panel": tooltips): after the pointer rests about a second
//! on one widget, its text (the language file's text number `HelpText`) at the pointer + (8, 20) in 640x480 units,
//! `%d` / `%s` filled in. `{}` and `|}` stand for the left and right mouse buttons: the original draws a mouse icon,
//! ours writes "(L)" / "(R)". Only with the original files (the texts are theirs).

use super::original_panel::{ux, uy};
use crate::ui_button::Interaction;
use crate::world::LevelList;
use bevy::prelude::*;
use pop3_format::language::Language;

/// How long the pointer rests on a widget before its tooltip shows, seconds (the original: the frame rate in frames,
/// at least 12).
const DELAY: f32 = 1.0;
/// The tooltip's offset from the pointer, 640x480 units.
const OFFSET: (f32, f32) = (8.0, 20.0);

/// What a widget's tooltip says: a language text number and what fills its `%d` / `%s`; None for no tooltip.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct HelpText(pub Option<(usize, Vec<HelpArg>)>);

impl HelpText {
    pub fn of(id: usize) -> Self {
        HelpText(Some((id, Vec::new())))
    }
}

/// A value for a text's `%d` or `%s`.
#[derive(Clone, Debug, PartialEq)]
pub enum HelpArg {
    Number(i64),
    Word(String),
}

/// `raw` with its mouse marks written out and its `%d` / `%s` filled from `args` in order (left as they are once
/// `args` runs out).
pub fn format_help(raw: &str, args: &[HelpArg]) -> String {
    let mut out = String::new();
    let mut args = args.iter();
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, chars.peek()) {
            ('{', Some('}')) => {
                chars.next();
                out.push_str("(L) ");
            }
            ('|', Some('}')) => {
                chars.next();
                out.push_str("(R) ");
            }
            ('%', Some(&k @ ('d' | 's'))) => match args.next() {
                Some(HelpArg::Number(n)) => {
                    chars.next();
                    out.push_str(&n.to_string());
                }
                Some(HelpArg::Word(w)) => {
                    chars.next();
                    out.push_str(w);
                }
                None => {
                    chars.next();
                    out.push('%');
                    out.push(k);
                }
            },
            _ => out.push(c),
        }
    }
    out
}

/// The texts of the player's install (English), None without them.
#[derive(Resource, Default)]
struct Texts(Option<Language>);

#[derive(Component)]
struct TooltipText;

pub struct PanelTooltipPlugin;

impl Plugin for PanelTooltipPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Texts>()
            .add_systems(Startup, (load_texts, spawn_tooltip))
            .add_systems(Update, show_tooltip);
    }
}

fn load_texts(levels: Res<LevelList>, look: Res<super::PanelLook>, mut texts: ResMut<Texts>) {
    if !levels.original || *look != super::PanelLook::Original {
        return;
    }
    let Some(install) = levels.data_dir.parent() else {
        return;
    };
    let dir = pop3_format::install::subdir(install, "language");
    texts.0 = Language::load(&dir, 0)
        .map_err(|e| warn!("original panel texts: {e}"))
        .ok();
}

fn spawn_tooltip(mut commands: Commands) {
    commands.spawn((
        TooltipText,
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(13.0),
            ..default()
        },
        TextColor(Color::srgb(1.0, 0.93, 0.62)),
        TextShadow::default(),
        BackgroundColor(Color::srgba(0.1, 0.07, 0.03, 0.85)),
        Node {
            position_type: PositionType::Absolute,
            padding: UiRect::axes(px(4), px(2)),
            max_width: px(260),
            ..default()
        },
        GlobalZIndex(i32::MAX - 1),
        Pickable::IGNORE,
        Visibility::Hidden,
    ));
}

/// The widget under the pointer since when; its tooltip once it has stayed `DELAY`.
fn show_tooltip(
    time: Res<Time>,
    texts: Res<Texts>,
    windows: Query<&Window>,
    widgets: Query<(Entity, &Interaction, &HelpText)>,
    mut tip: Query<(&mut Text, &mut Node, &mut Visibility), With<TooltipText>>,
    mut since: Local<Option<(Entity, f32)>>,
) {
    let Ok((mut text, mut node, mut vis)) = tip.single_mut() else {
        return;
    };
    let hovered = widgets
        .iter()
        .find(|(_, i, h)| **i != Interaction::None && h.0.is_some());
    let now = time.elapsed_secs();
    match (hovered, *since) {
        (Some((e, ..)), Some((was, _))) if e == was => {}
        (Some((e, ..)), _) => *since = Some((e, now)),
        (None, _) => *since = None,
    }
    let shown = hovered
        .filter(|_| since.is_some_and(|(_, t)| now - t >= DELAY))
        .and_then(|(_, _, h)| {
            let (id, args) = h.0.as_ref()?;
            Some(format_help(texts.0.as_ref()?.get(*id)?, args))
        });
    let cursor = windows.iter().next().and_then(Window::cursor_position);
    let (Some(s), Some(at), Some(window)) = (shown, cursor, windows.iter().next()) else {
        vis.set_if_neq(Visibility::Hidden);
        return;
    };
    if text.0 != s {
        text.0 = s;
    }
    let (dx, dy) = (vw_px(ux(OFFSET.0), window), vh_px(uy(OFFSET.1), window));
    node.left = px(at.x + dx);
    node.top = px(at.y + dy);
    vis.set_if_neq(Visibility::Inherited);
}

fn vw_px(v: Val, window: &Window) -> f32 {
    if let Val::Vw(p) = v {
        p / 100.0 * window.width()
    } else {
        0.0
    }
}

fn vh_px(v: Val, window: &Window) -> f32 {
    if let Val::Vh(p) = v {
        p / 100.0 * window.height()
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mouse_marks_and_values_are_written_out() {
        assert_eq!(
            format_help("Thing: {}pick. |}drop.", &[]),
            "Thing: (L) pick. (R) drop."
        );
        assert_eq!(
            format_help("All (%d of %d)", &[HelpArg::Number(3), HelpArg::Number(9)]),
            "All (3 of 9)"
        );
        assert_eq!(
            format_help("%s flag", &[HelpArg::Word("Red".into())]),
            "Red flag"
        );
        assert_eq!(
            format_help("50% and %d", &[]),
            "50% and %d",
            "nothing to fill"
        );
    }
}
