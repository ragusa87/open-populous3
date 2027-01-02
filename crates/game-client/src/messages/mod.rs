//! The level's messages on screen (ui-and-editor.md "Notifications", rev/ui.md "Messages: icons and the
//! message dialog"): their icons falling into a column right of the panel, and the open one's dialog. The list and
//! the dialog's opening and closing are game-core's (`GameMap::messages`); here the falling, the drawing, the
//! clicks and keys turned into commands. Original look with the original files, ours without.

mod book;
pub mod dialog_art;
mod goal;
mod stack;
mod view;

pub use book::MessageBook;
pub(crate) use view::{CARD, CARD_TEXT};

use crate::audio::{PlaySound, SoundCue};
use crate::camera::CameraRig;
use crate::units::{GameSchedule, PLAYER};
use crate::world::CurrentMap;
use bevy::prelude::*;
use game_core::command::Command;
use game_core::message::{Dialog, Message, MessageId, MessageKind};
use stack::Stack;

pub struct MessagesPlugin;

impl Plugin for MessagesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MessageBook>()
            .init_resource::<Falling>()
            .init_resource::<ReturnPoint>()
            .init_resource::<BattleViews>()
            .init_resource::<view::DialogAssets>()
            .init_resource::<goal::Goal>()
            .add_systems(Startup, (book::load, view::spawn))
            .add_systems(Update, book::load.run_if(crate::language::switched))
            .add_systems(
                Update,
                (
                    book::follow_level,
                    goal::follow,
                    view::load_dialog_assets,
                    fall,
                    view::icons,
                    view::dialog,
                    view::dialog_frame,
                    view::grow,
                    view::scale_text,
                )
                    .chain()
                    .in_set(crate::menu::Gameplay),
            )
            .add_systems(
                Update,
                (goal::click, icon_clicks, dialog_buttons, dialog_keys)
                    .in_set(crate::menu::Gameplay),
            )
            .add_systems(Update, view::hide_outside_game.after(view::scale_text));
    }
}

/// The icons' fall, stepped at the original's frame rate.
#[derive(Resource, Default)]
struct Falling {
    stack: Stack,
    behind: f32,
    /// The dialog shown and since when it grows (seconds, `Time`), once its icon landed.
    growing: Option<(Dialog, f32)>,
    /// The dialog just closed and since when it shrinks back into its icon.
    shrinking: Option<(Dialog, f32)>,
}

impl Falling {
    /// The dialog on screen, still shrinking or not.
    fn drawn(&self) -> Option<Dialog> {
        self.growing.or(self.shrinking).map(|(d, _)| d)
    }
}

/// Where a message's zoom looks, cells.
fn place(m: &Message) -> Option<Vec2> {
    m.zoom.map(crate::script_ui::zoom_focus)
}

/// Where an alert's click takes a camera that looks at `focus` or is on its way there: to its place, or, already there,
/// back to the view it was looked at from (`back`) [ours], but for a battle alert (`BattleViews`).
fn alert_view(m: &Message, back: Option<(MessageId, Vec2)>, focus: Vec2) -> Option<Vec2> {
    let at = place(m)?;
    let there = crate::camera::torus_delta(focus, at).length() < IN_SIGHT;
    let from = back.filter(|b| m.text.is_none() && !m.kind.is_battle() && there && b.0 == m.id);
    Some(from.map_or(at, |(_, from)| from))
}

/// How near its place (cells) counts as looking at it.
const IN_SIGHT: f32 = 8.0;

/// Where the camera was, and its yaw, before a message zoomed it, for `return_on_ok` and an alert's second click.
#[derive(Resource, Default)]
struct ReturnPoint(Option<(MessageId, Vec2, f32)>);

/// The camera's view as each battle alert on screen was made, which its second click goes back to (rev/people.md, the
/// "return zoom" flag [exe]).
#[derive(Resource, Default)]
struct BattleViews(Vec<BattleView>);

#[derive(Clone, Copy, Debug, PartialEq)]
struct BattleView {
    of: MessageId,
    focus: Vec2,
    yaw: f32,
    /// Its place was looked at: the next click goes back.
    looked: bool,
}

impl BattleViews {
    /// Follows the messages: `new` battle alerts were made while looking at `focus` with `yaw`; those not in `all` are gone.
    fn follow(&mut self, all: &[MessageId], new: &[MessageId], (focus, yaw): (Vec2, f32)) {
        self.0.retain(|v| all.contains(&v.of));
        self.0.extend(new.iter().map(|&of| BattleView {
            of,
            focus,
            yaw,
            looked: false,
        }));
    }

    /// A click on `m`: the view to go back to, on the second one on a battle alert.
    fn click(&mut self, m: MessageId) -> Option<(Vec2, f32)> {
        let v = self.0.iter_mut().find(|v| v.of == m)?;
        std::mem::replace(&mut v.looked, true).then_some((v.focus, v.yaw))
    }
}

/// Whether a battle alert just made is about a place already in sight, within 8 cells of the camera's look point
/// `focus`: it never shows, deleted before its icon falls (rev/ui.md "Alerts, group numbers and tower coverage").
fn in_sight(m: &game_core::message::Message, focus: Vec2) -> bool {
    m.kind.is_battle()
        && place(m).is_some_and(|at| crate::camera::torus_delta(focus, at).length() < IN_SIGHT)
}

fn fall(
    time: Res<Time>,
    map: Res<CurrentMap>,
    rig: Res<CameraRig>,
    goal: Res<goal::Goal>,
    mut schedule: ResMut<GameSchedule>,
    mut falling: ResMut<Falling>,
    mut views: ResMut<BattleViews>,
    mut sounds: MessageWriter<PlaySound>,
) {
    let seen: Vec<MessageId> = map
        .0
        .messages
        .list()
        .iter()
        .filter(|m| falling.stack.get(m.id).is_none() && in_sight(m, rig.focus))
        .map(|m| m.id)
        .collect();
    for &message in &seen {
        schedule.0.issue(Command::DeleteMessage {
            player: PLAYER,
            message,
            by_hand: false,
        });
    }
    let list: Vec<(MessageId, u32)> = map
        .0
        .messages
        .list()
        .iter()
        .filter(|m| !seen.contains(&m.id))
        .map(|m| (m.id, m.kind.bounce()))
        .collect();
    falling.stack.base = if goal.shown() { stack::ICON_H } else { 0 };
    let mut new = falling.stack.sync(&list);
    let arrived = !new.is_empty();
    new.retain(|&id| map.0.messages.get(id).is_some_and(|m| m.kind.is_battle()));
    let all: Vec<MessageId> = list.iter().map(|(id, _)| *id).collect();
    views.follow(&all, &new, (rig.focus, rig.yaw));
    if arrived {
        sounds.write(PlaySound::flat(SoundCue::MessageNew));
    }
    falling.behind += time.delta_secs() * stack::STEPS_PER_SEC;
    let mut bounced = false;
    let mut landed = Vec::new();
    while falling.behind >= 1.0 {
        falling.behind -= 1.0;
        for e in falling.stack.step() {
            match e {
                stack::Event::Bounced => bounced = true,
                stack::Event::Landed(id) => landed.push(id),
            }
        }
    }
    falling.behind = falling.behind.min(1.0);
    if bounced {
        sounds.write(PlaySound::flat(SoundCue::MessageBounce));
    }
    let open = map.0.messages.dialog();
    let ready = match open {
        Some(Dialog::Message(id)) => {
            falling.stack.get(id).is_none_or(|i| i.landed) || landed.contains(&id)
        }
        Some(Dialog::Plain(_)) => true,
        None => false,
    };
    falling.shrinking = falling
        .shrinking
        .filter(|(_, since)| time.elapsed_secs() - since < view::GROW_SECS);
    match (open, falling.growing) {
        (None, was) => {
            if let Some((d @ Dialog::Message(_), _)) = was {
                falling.shrinking = Some((d, time.elapsed_secs()));
            }
            falling.growing = None;
        }
        (Some(d), Some((was, _))) if d == was => {}
        (Some(d), _) if ready => falling.growing = Some((d, time.elapsed_secs())),
        _ => {}
    }
}

/// What a click on a message's icon does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct IconAction {
    open: bool,
    close: bool,
    delete: bool,
    zoom: bool,
}

/// Left click: opens its text (OK if it is the open one), with a zoom for `lmb_zooms`; one with no text (an alert)
/// looks at its place instead [ours]. Right click: looks at its place (and opens it for `rmb_opens`); Shift + right
/// click deletes it.
fn icon_action(m: &Message, open: Option<Dialog>, left: bool, shift: bool) -> IconAction {
    let zoom = m.zoom.is_some();
    if left {
        if open == Some(Dialog::Message(m.id)) {
            IconAction {
                close: true,
                ..default()
            }
        } else if open.is_some() {
            IconAction::default()
        } else if m.text.is_none() {
            IconAction { zoom, ..default() }
        } else {
            IconAction {
                open: true,
                zoom: zoom && m.lmb_zooms,
                ..default()
            }
        }
    } else if shift {
        IconAction {
            delete: true,
            ..default()
        }
    } else if open.is_none() {
        IconAction {
            open: m.rmb_opens,
            zoom,
            ..default()
        }
    } else {
        IconAction::default()
    }
}

fn icon_clicks(
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    map: Res<CurrentMap>,
    icons: Query<(&view::MessageIcon, &bevy::picking::hover::Hovered)>,
    mut schedule: ResMut<GameSchedule>,
    mut rig: ResMut<CameraRig>,
    mut back: ResMut<ReturnPoint>,
    mut views: ResMut<BattleViews>,
    mut sounds: MessageWriter<PlaySound>,
) {
    let (left, right) = (
        mouse.just_pressed(MouseButton::Left),
        mouse.just_pressed(MouseButton::Right),
    );
    if !left && !right {
        return;
    }
    let Some((icon, _)) = icons.iter().find(|(_, h)| h.get()) else {
        return;
    };
    let Some(m) = map.0.messages.get(icon.0) else {
        return;
    };
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let action = icon_action(m, map.0.messages.dialog(), left, shift);
    sounds.write(PlaySound::flat(SoundCue::Click));
    if action.close {
        schedule.0.issue(Command::CloseMessage {
            player: PLAYER,
            delete: false,
        });
    }
    if action.delete {
        schedule.0.issue(Command::DeleteMessage {
            player: PLAYER,
            message: m.id,
            by_hand: true,
        });
    }
    if action.open {
        schedule.0.issue(Command::OpenMessage {
            player: PLAYER,
            message: m.id,
        });
    }
    if action.zoom
        && let Some((focus, yaw)) = views.click(m.id)
    {
        rig.fly_to_view(focus, yaw);
        schedule.0.issue(Command::DeleteMessage {
            player: PLAYER,
            message: m.id,
            by_hand: true,
        });
    } else if action.zoom
        && let Some(to) = alert_view(m, back.0.map(|(id, at, _)| (id, at)), rig.bound_for())
    {
        // Gone back: the next click looks at the place again.
        back.0 = (Some(to) == place(m)).then_some((m.id, rig.focus, rig.yaw));
        // Only a script's message says which way to look; an alert keeps the camera's.
        match m.zoom.filter(|_| m.kind == MessageKind::Information) {
            Some(z) => rig.fly_to_view(to, crate::script_ui::zoom_yaw(z)),
            None => rig.fly_to(to),
        }
    }
}

/// What a dialog button does.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Ok,
    Delete,
    Save,
    Exit,
}

fn dialog_buttons(
    buttons: Query<
        (&Choice, &crate::ui_button::Interaction),
        Changed<crate::ui_button::Interaction>,
    >,
    mouse: Res<ButtonInput<MouseButton>>,
    map: Res<CurrentMap>,
    mut schedule: ResMut<GameSchedule>,
    mut rig: ResMut<CameraRig>,
    mut back: ResMut<ReturnPoint>,
    mut next: ResMut<NextState<crate::menu::AppState>>,
    mut save: MessageWriter<crate::savegame::QuickSave>,
    mut sounds: MessageWriter<PlaySound>,
) {
    if !mouse.just_released(MouseButton::Left) {
        return;
    }
    for (choice, i) in &buttons {
        if *i != crate::ui_button::Interaction::Hovered {
            continue;
        }
        sounds.write(PlaySound::flat(SoundCue::Click));
        match choice {
            Choice::Ok => close(&map, false, &mut schedule, &mut rig, &mut back),
            Choice::Delete => close(&map, true, &mut schedule, &mut rig, &mut back),
            Choice::Save => {
                save.write(crate::savegame::QuickSave);
            }
            Choice::Exit => {
                close(&map, false, &mut schedule, &mut rig, &mut back);
                next.set(crate::menu::AppState::Paused);
            }
        }
    }
}

/// Return is OK.
fn dialog_keys(
    raw: Res<ButtonInput<KeyCode>>,
    map: Res<CurrentMap>,
    mut schedule: ResMut<GameSchedule>,
    mut rig: ResMut<CameraRig>,
    mut back: ResMut<ReturnPoint>,
    mut sounds: MessageWriter<PlaySound>,
) {
    if map.0.messages.holds_turn() && raw.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]) {
        sounds.write(PlaySound::flat(SoundCue::Click));
        close(&map, false, &mut schedule, &mut rig, &mut back);
    }
}

/// OK or Delete: the command, and the camera back where it was for a `return_on_ok` message that zoomed it.
fn close(
    map: &CurrentMap,
    delete: bool,
    schedule: &mut GameSchedule,
    rig: &mut CameraRig,
    back: &mut ReturnPoint,
) {
    if let Some(Dialog::Message(id)) = map.0.messages.dialog()
        && map.0.messages.get(id).is_some_and(|m| m.return_on_ok)
        && let Some((was, at, yaw)) = back.0
        && was == id
    {
        rig.fly_to_view(at, yaw);
        back.0 = None;
    }
    schedule.0.issue(Command::CloseMessage {
        player: PLAYER,
        delete,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::message::{MessageText, MessageZoom};

    fn battle_alert() -> game_core::message::Messages {
        let mut messages = game_core::message::Messages::default();
        messages.add(
            game_core::message::MessageKind::BattleAlert,
            None,
            game_core::time::Tick::ZERO,
        );
        messages.last_mut().unwrap().zoom = Some(MessageZoom {
            at: (512, 512),
            angle: 0,
        });
        messages
    }

    #[test]
    fn a_left_click_on_an_alert_looks_at_its_place() {
        let mut messages = battle_alert();
        let m = &*messages.last_mut().unwrap();
        let look = IconAction {
            zoom: true,
            ..default()
        };
        assert_eq!(icon_action(m, None, true, false), look);
        assert_eq!(icon_action(m, None, false, false), look);
        assert!(icon_action(m, None, false, true).delete);
        assert_eq!(
            icon_action(m, Some(Dialog::Plain(MessageText::Tip(1))), true, false),
            IconAction::default(),
            "not while a dialog is open"
        );
    }

    #[test]
    fn a_second_click_on_a_battle_alert_goes_back_to_the_view_it_was_made_at() {
        let mut messages = battle_alert();
        let id = messages.last_mut().unwrap().id;
        let made = (Vec2::new(60.0, 60.0), 0.5);
        let mut views = BattleViews::default();
        views.follow(&[id], &[id], made);
        views.follow(&[id], &[], (Vec2::ONE, 2.0));
        assert_eq!(views.click(id), None, "looks at its place first");
        assert_eq!(views.click(id), Some(made));
        views.follow(&[], &[], made);
        assert_eq!(views.click(id), None, "gone with its alert");
    }

    #[test]
    fn a_second_click_on_another_alert_goes_back_to_the_view_before() {
        let mut messages = battle_alert();
        let m = messages.last_mut().unwrap();
        m.kind = MessageKind::WorshipAlert;
        let (at, home) = (Vec2::ONE, Vec2::new(60.0, 60.0));
        assert_eq!(alert_view(m, None, home), Some(at));
        assert_eq!(alert_view(m, Some((m.id, home)), at), Some(home));
        let away = Vec2::new(30.0, 60.0);
        assert_eq!(
            alert_view(m, Some((m.id, home)), away),
            Some(at),
            "moved on meanwhile: looks there again"
        );
        m.text = Some(MessageText::Script(1));
        assert_eq!(
            alert_view(m, Some((m.id, home)), at),
            Some(at),
            "alerts only"
        );
    }

    #[test]
    fn a_left_click_on_a_text_opens_it() {
        let mut messages = battle_alert();
        let m = messages.last_mut().unwrap();
        m.text = Some(MessageText::Script(1));
        let a = icon_action(m, None, true, false);
        assert!(a.open && !a.zoom);
        m.lmb_zooms = true;
        assert!(icon_action(m, None, true, false).zoom);
        assert!(icon_action(m, Some(Dialog::Message(m.id)), true, false).close);
    }

    #[test]
    fn a_fight_in_sight_is_not_told() {
        use game_core::message::MessageKind;
        let mut messages = game_core::message::Messages::default();
        let at = |x: u16| {
            Some(MessageZoom {
                at: (x * 512, 0),
                angle: 0,
            })
        };
        messages.add(MessageKind::BattleAlert, None, game_core::time::Tick::ZERO);
        let m = messages.last_mut().unwrap();
        m.zoom = at(5);
        assert!(in_sight(m, Vec2::new(126.0, 1.0)), "across the map's edge");
        assert!(!in_sight(m, Vec2::new(20.0, 1.0)));
        m.kind = MessageKind::WorshipAlert;
        assert!(!in_sight(m, Vec2::new(5.0, 0.0)), "only battles");
    }
}
