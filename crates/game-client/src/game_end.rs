//! The match's end (`docs/specs/outcome.md`), the original's flow (rev/ui.md "Player input: the keymap and HUD
//! clicks"): once `GameMap::outcome` is set (automatic elimination, Armageddon or the script), the game plays on,
//! a line at the top saying how it ended, until Space (with no plan held and no flyby to skip) opens the end
//! dialog, the level's status screen (`AppState::Ended`, everything in `menu::Gameplay` frozen as when paused),
//! with every tribe's numbers (`status_screen::status_rows`). Only Space (or a click on its button) closes it,
//! leaving for the main menu, the same `menu::leave_to_menu` the pause menu uses. In the tutorial Space leaves at
//! once, with no dialog (rev/levels.md "Campaign progress and the tutorial flag").

use crate::boot::LoadTarget;
use crate::credits_roll::{RollCredits, ends_campaign};
use crate::levels::{CustomWon, Progress, playing_campaign, playing_custom};
use crate::menu::{AppState, DIM, GameSetup, HIGHLIGHT, ITEM, MenuNav, TEXT, leave_to_menu};
use crate::messages::{CARD, CARD_TEXT};
use crate::texts::{t, t_name, t_with, translated};
use crate::ui_button::Interaction;
use crate::units::PLAYER;
use crate::world::{CurrentMap, LevelList};
use bevy::prelude::*;
use game_core::outcome::Reason;
use game_core::tribes::TribeId;

/// How the local player should read the result: did their tribe win, lose, or is there no local tribe to judge it
/// by yet (a future spectator case — `game-net` has no such concept today).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Victory,
    Defeat,
    Draw,
    Announced(TribeId),
}

/// `local: None` is the future spectator case; today the client always passes `Some(units::PLAYER)`. `won`
/// (`GameMap::on_winning_side`): a tribe that won along with `winner` is shown `Victory` too.
pub fn verdict(
    winner: Option<TribeId>,
    local: Option<TribeId>,
    won: impl Fn(TribeId) -> bool,
) -> Verdict {
    match (winner, local) {
        (None, _) => Verdict::Draw,
        (Some(w), None) => Verdict::Announced(w),
        (Some(w), Some(me)) if w == me || won(me) => Verdict::Victory,
        (Some(_), Some(_)) => Verdict::Defeat,
    }
}

/// What the dialog shows: a headline, why, and every tribe's survivor count (`tribes`, in owner order).
#[derive(Clone, Debug, PartialEq)]
pub struct EndView {
    pub headline: String,
    pub subtext: String,
    pub tribes: Vec<(TribeId, u16)>,
}

pub fn end_view(verdict: Verdict, reason: Reason, tribes: Vec<(TribeId, u16)>) -> EndView {
    let headline = match verdict {
        Verdict::Victory => t("victory").to_string(),
        Verdict::Defeat => t("defeat").to_string(),
        Verdict::Draw => t("draw").to_string(),
        Verdict::Announced(tribe) => {
            t_with("tribe-won", [("tribe", t_name(&tribe.to_string()).into())])
        }
    };
    let subtext = match reason {
        Reason::Eliminated if verdict == Verdict::Defeat => t("end-wiped-out"),
        Reason::Eliminated => t("end-eliminated"),
        Reason::Armageddon => t("end-armageddon"),
        Reason::Scripted => t("end-scripted"),
    }
    .to_string();
    EndView {
        headline,
        subtext,
        tribes,
    }
}

/// The campaign level just won, if the match was one won by the player (`levels::playing_campaign`).
pub fn campaign_won(verdict: Verdict, campaign: Option<u8>) -> Option<u8> {
    campaign.filter(|_| verdict == Verdict::Victory)
}

/// What Space does once the match is over and nothing comes first (a held plan, a flyby to skip;
/// `keymap::space_action`): the end dialog, or in the tutorial straight out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndStep {
    Dialog,
    Leave,
}

pub fn end_step(over: bool, space: crate::keymap::SpaceAction, tutorial: bool) -> Option<EndStep> {
    (over && space == crate::keymap::SpaceAction::Other).then_some(if tutorial {
        EndStep::Leave
    } else {
        EndStep::Dialog
    })
}

/// The tutorial's Space at the end: leave without the dialog (`leave_at_once`).
#[derive(Resource, Default)]
struct LeaveAtOnce(bool);

#[derive(Component)]
struct EndRoot;
#[derive(Component)]
struct EndHeadline;
#[derive(Component)]
struct EndSubtext;
/// Every tribe's numbers in the dialog.
#[derive(Component)]
struct EndStats;
/// The line at the top once the match is over, until Space.
#[derive(Component)]
struct EndHint;
/// The "Press Space or click to continue" button: only a click actually on it dismisses the dialog, not anywhere
/// on screen (the backdrop behind it is not itself clickable).
#[derive(Component)]
struct DismissButton;

pub struct GameEndPlugin;

impl Plugin for GameEndPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LeaveAtOnce>()
            .init_resource::<LastWin>()
            .add_systems(Startup, (spawn_end_root, spawn_hint))
            .add_systems(
                Update,
                (end_keys, show_hint)
                    .in_set(crate::menu::Gameplay)
                    .run_if(in_state(AppState::Playing)),
            )
            .add_systems(
                Update,
                game_end_from_env
                    .in_set(crate::menu::Gameplay)
                    .run_if(in_state(AppState::Playing)),
            )
            .add_systems(Update, show_ended.run_if(state_changed::<AppState>))
            .add_systems(OnEnter(AppState::Ended), record_win)
            .add_systems(
                Update,
                (leave_at_once, dismiss_keys, dismiss_mouse).run_if(in_state(AppState::Ended)),
            );
    }
}

/// Space once the match is over: the end dialog, or in the tutorial straight out.
fn end_keys(
    keys: Res<ButtonInput<KeyCode>>,
    map: Res<CurrentMap>,
    blueprint: Res<crate::blueprint::Blueprint>,
    mut leave: ResMut<LeaveAtOnce>,
    mut state: ResMut<NextState<AppState>>,
) {
    if !keys.just_pressed(KeyCode::Space) {
        return;
    }
    let space =
        crate::keymap::space_action(blueprint.is_active(), crate::flyby::space_skips(&map.0));
    if let Some(step) = end_step(map.0.outcome.is_some(), space, map.0.tutorial) {
        leave.0 = step == EndStep::Leave;
        state.set(AppState::Ended);
    }
}

/// The tutorial's end: out to the main menu at once.
fn leave_at_once(
    mut leave: ResMut<LeaveAtOnce>,
    mut game: GameSetup,
    mut nav: ResMut<MenuNav>,
    mut state: ResMut<NextState<AppState>>,
    mut credits: MessageWriter<RollCredits>,
) {
    if std::mem::take(&mut leave.0) {
        let won = LastWin::Nothing;
        dismiss(&mut game, &mut nav, &mut state, &mut credits, won);
    }
}

/// The line at the top once the match is over: how it ended, and Space to go on.
fn show_hint(map: Res<CurrentMap>, mut hint: Query<(&mut Text, &mut Visibility), With<EndHint>>) {
    let Ok((mut text, mut vis)) = hint.single_mut() else {
        return;
    };
    let Some(outcome) = map.0.outcome else {
        vis.set_if_neq(Visibility::Hidden);
        return;
    };
    let v = verdict(outcome.winner, Some(PLAYER), |t| map.0.on_winning_side(t));
    let line = hint_line(&end_view(v, outcome.reason, Vec::new()).headline);
    if text.0 != line {
        text.0 = line;
    }
    vis.set_if_neq(Visibility::Inherited);
}

pub fn hint_line(headline: &str) -> String {
    t_with("end-hint", [("headline", headline.into())])
}

fn spawn_hint(mut commands: Commands, overlay: Single<Entity, With<crate::camera::OverlayCamera>>) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                top: px(80),
                justify_content: JustifyContent::Center,
                ..default()
            },
            UiTargetCamera(*overlay),
            Pickable::IGNORE,
        ))
        .with_child((
            EndHint,
            Text::new(""),
            TextFont {
                font_size: FontSize::Px(22.0),
                ..default()
            },
            TextColor(TEXT),
            Node {
                padding: UiRect::axes(px(18), px(8)),
                border_radius: BorderRadius::all(px(8)),
                ..default()
            },
            BackgroundColor(CARD),
            Visibility::Hidden,
        ));
}

fn spawn_end_root(
    mut commands: Commands,
    overlay: Single<Entity, With<crate::camera::OverlayCamera>>,
) {
    commands
        .spawn((
            EndRoot,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(DIM),
            GlobalZIndex(i32::MAX - 10),
            UiTargetCamera(*overlay),
            Visibility::Hidden,
        ))
        .with_children(|root| {
            // The message dialog's card: the text is read on it, not over the game.
            root.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    padding: UiRect::axes(px(32), px(22)),
                    row_gap: px(14),
                    border: UiRect::top(px(4)),
                    border_radius: BorderRadius::all(px(10)),
                    ..default()
                },
                BackgroundColor(CARD),
                BorderColor::all(HIGHLIGHT),
                BoxShadow::default(),
            ))
            .with_children(|card| {
                card.spawn((
                    EndHeadline,
                    Text::new(""),
                    TextFont {
                        font_size: FontSize::Px(44.0),
                        ..default()
                    },
                    TextColor(TEXT),
                ));
                card.spawn((
                    EndSubtext,
                    Text::new(""),
                    // A level's ending is several lines.
                    Node {
                        max_width: px(620),
                        ..default()
                    },
                    TextLayout::justify(Justify::Center),
                    TextFont {
                        font_size: FontSize::Px(16.0),
                        ..default()
                    },
                    TextColor(CARD_TEXT),
                ));
                card.spawn((
                    EndStats,
                    Text::new(""),
                    TextFont {
                        font_size: FontSize::Px(15.0),
                        ..default()
                    },
                    TextColor(CARD_TEXT),
                ));
                card.spawn((
                    DismissButton,
                    crate::ui_button::button(),
                    Node {
                        margin: UiRect::top(px(10)),
                        padding: UiRect::axes(px(16), px(8)),
                        border: UiRect::all(px(2)),
                        ..default()
                    },
                    BackgroundColor(ITEM),
                    BorderColor::all(HIGHLIGHT),
                ))
                .with_child((
                    translated("end-continue"),
                    TextFont {
                        font_size: FontSize::Px(13.0),
                        ..default()
                    },
                    TextColor(TEXT),
                ));
            });
        });
}

fn show_ended(
    state: Res<State<AppState>>,
    map: Res<CurrentMap>,
    mut root: Query<&mut Visibility, With<EndRoot>>,
    mut headline: Query<&mut Text, (With<EndHeadline>, Without<EndSubtext>)>,
    mut subtext: Query<&mut Text, (With<EndSubtext>, Without<EndHeadline>, Without<EndStats>)>,
    mut stats: Query<&mut Text, (With<EndStats>, Without<EndHeadline>, Without<EndSubtext>)>,
    leave: Res<LeaveAtOnce>,
    levels: Res<LevelList>,
    target: Res<LoadTarget>,
) {
    let Ok(mut vis) = root.single_mut() else {
        return;
    };
    if *state.get() != AppState::Ended || leave.0 {
        *vis = Visibility::Hidden;
        return;
    }
    *vis = Visibility::Inherited;
    let Some(outcome) = map.0.outcome else { return };
    let v = verdict(outcome.winner, Some(PLAYER), |t| map.0.on_winning_side(t));
    let tribes: Vec<(TribeId, u16)> = map
        .0
        .tribes
        .all()
        .map(|t| (t, map.0.headcount(t).total()))
        .collect();
    let view = end_view(v, outcome.reason, tribes);
    if let Ok(mut t) = headline.single_mut() {
        t.0 = view.headline;
    }
    if let Ok(mut t) = subtext.single_mut() {
        let ending = ending(&map, &levels, &target).map(str::to_string);
        t.0 = ending.unwrap_or(view.subtext);
    }
    if let Ok(mut t) = stats.single_mut() {
        let rows = crate::status_screen::visible_rows(
            crate::status_screen::status_rows(&map.0),
            PLAYER,
            true,
        );
        t.0 = crate::status_screen::status_text(map.0.now.to_wire(), &rows);
    }
}

/// The campaign level the player won, if any (`campaign_won`).
fn won_level(map: &CurrentMap, levels: &LevelList, target: &LoadTarget) -> Option<u8> {
    let outcome = map.0.outcome?;
    let start = match target {
        LoadTarget::Game { start, .. } => Some(*start),
        LoadTarget::Boot { .. } => None,
    };
    campaign_won(
        verdict(outcome.winner, Some(PLAYER), |t| map.0.on_winning_side(t)),
        playing_campaign(levels, start),
    )
}

/// Whether the player lost a campaign level (the same checks as `won_level`).
fn lost_level(map: &CurrentMap, levels: &LevelList, target: &LoadTarget) -> bool {
    let (Some(outcome), LoadTarget::Game { start, .. }) = (map.0.outcome, target) else {
        return false;
    };
    playing_campaign(levels, Some(*start)).is_some()
        && verdict(outcome.winner, Some(PLAYER), |t| map.0.on_winning_side(t)) == Verdict::Defeat
}

/// What the match just ended won, for the dialog's dismiss.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
enum LastWin {
    #[default]
    Nothing,
    /// A level of the level page (the campaign's or ours).
    Level,
    /// The level its campaign ends with.
    Campaign,
}

/// The level of ours the player won, if any: its folder.
fn won_custom<'a>(map: &CurrentMap, levels: &'a LevelList, target: &LoadTarget) -> Option<&'a str> {
    let (Some(outcome), LoadTarget::Game { start, .. }) = (map.0.outcome, target) else {
        return None;
    };
    let won = verdict(outcome.winner, Some(PLAYER), |t| map.0.on_winning_side(t));
    playing_custom(levels, Some(*start)).filter(|_| won == Verdict::Victory)
}

/// What the level of ours just won says at its end, if it does.
fn ending<'a>(map: &CurrentMap, levels: &'a LevelList, target: &LoadTarget) -> Option<&'a str> {
    won_custom(map, levels, target)?;
    let level = levels.custom_at(levels.index)?;
    level.texts.get(crate::level_texts::ENDING)
}

/// A level of ours won: marked so. A campaign level won: the levels it leads to open (`levels::Progress::win`, kept by `levels::CampaignPlugin`);
/// one lost: the first not won (`Progress::lose`).
fn record_win(
    map: Res<CurrentMap>,
    levels: Res<LevelList>,
    target: Res<LoadTarget>,
    mut progress: ResMut<Progress>,
    mut custom_won: ResMut<CustomWon>,
    mut save: MessageWriter<crate::user_settings::SaveSettings>,
    mut last: ResMut<LastWin>,
) {
    let campaign = won_level(&map, &levels, &target);
    let custom = won_custom(&map, &levels, &target);
    *last = if ends_campaign(campaign, custom, &levels, &custom_won) {
        LastWin::Campaign
    } else if campaign.is_some() || custom.is_some() {
        LastWin::Level
    } else {
        LastWin::Nothing
    };
    if let LoadTarget::Game { start, .. } = &*target
        && map.0.outcome.is_some()
        && let Some(n) = playing_campaign(&levels, Some(*start))
    {
        progress.mark(n, map.0.record_flags());
    }
    if let Some(folder) = custom {
        if custom_won.0.insert(folder.to_string()) {
            save.write_default();
        }
    } else if let Some(n) = campaign {
        progress.win(n);
        let kept = progress
            .next_abilities(crate::levels::campaign_spec(&levels).as_ref())
            .unwrap_or_default();
        progress.abilities = Some(map.0.campaign_abilities(kept));
    } else if lost_level(&map, &levels, &target) {
        progress.lose();
    }
}

/// Back to the main menu: on the level page after a win there, under the credits at the campaign's end.
fn dismiss(
    game: &mut GameSetup,
    nav: &mut MenuNav,
    state: &mut NextState<AppState>,
    credits: &mut MessageWriter<RollCredits>,
    won: LastWin,
) {
    leave_to_menu(game, nav, state);
    match won {
        LastWin::Nothing => {}
        LastWin::Level => nav.open_levels(),
        LastWin::Campaign => {
            credits.write_default();
        }
    }
}

fn dismiss_keys(
    keys: Res<ButtonInput<KeyCode>>,
    last: Res<LastWin>,
    mut game: GameSetup,
    mut nav: ResMut<MenuNav>,
    mut state: ResMut<NextState<AppState>>,
    mut credits: MessageWriter<RollCredits>,
) {
    if keys.just_pressed(KeyCode::Space) {
        dismiss(&mut game, &mut nav, &mut state, &mut credits, *last);
    }
}

fn dismiss_mouse(
    buttons: Query<&Interaction, (With<DismissButton>, Changed<Interaction>)>,
    last: Res<LastWin>,
    mut game: GameSetup,
    mut nav: ResMut<MenuNav>,
    mut state: ResMut<NextState<AppState>>,
    mut credits: MessageWriter<RollCredits>,
) {
    if buttons.iter().any(|i| *i == Interaction::Pressed) {
        dismiss(&mut game, &mut nav, &mut state, &mut credits, *last);
    }
}

/// Dev: `GAME_END=victory|defeat|draw` jumps straight to the dialog with a synthetic verdict, for quick layout
/// review (same `Local<bool>`-guarded shape as `menu::menu_from_env`); `GAME_END=eliminate:<tribe>`
/// (+`GAME_END_TICKS=N`) is the more realistic hook — empties that tribe's units directly and runs N ticks, so
/// game-core's own `check_elimination` produces a *real* `Outcome`, exercising the whole pipeline.
fn game_end_from_env(
    mut done: Local<bool>,
    mut map: ResMut<CurrentMap>,
    mut state: ResMut<NextState<AppState>>,
) {
    if std::mem::replace(&mut *done, true) {
        return;
    }
    let Ok(value) = std::env::var("GAME_END") else {
        return;
    };
    if let Some(tribe) = value
        .strip_prefix("eliminate:")
        .and_then(|t| t.parse::<u8>().ok())
        .and_then(TribeId::from_u8)
    {
        map.0.units.retain(|u| u.owner != tribe);
        let ticks: u32 = std::env::var("GAME_END_TICKS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(1);
        map.0.run(game_core::time::Ticks::new(ticks));
        return;
    }
    let winner = match value.as_str() {
        "victory" => Some(PLAYER),
        "defeat" => Some(PLAYER.next()),
        "draw" => None,
        _ => return,
    };
    map.0.declare_outcome(winner, Reason::Eliminated);
    state.set(AppState::Ended);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_won_campaign_level_counts() {
        assert_eq!(campaign_won(Verdict::Victory, Some(3)), Some(3));
        assert_eq!(campaign_won(Verdict::Defeat, Some(3)), None);
        assert_eq!(campaign_won(Verdict::Draw, Some(3)), None);
        assert_eq!(
            campaign_won(Verdict::Victory, None),
            None,
            "a sandbox, the tutorial or another level"
        );
    }

    #[test]
    fn a_tribe_that_won_along_with_the_winner_sees_a_victory() {
        use TribeId::{Blue, Red, Yellow};
        assert_eq!(verdict(Some(Blue), Some(Blue), |_| false), Verdict::Victory);
        assert_eq!(
            verdict(Some(Red), Some(Blue), |t| t == Blue),
            Verdict::Victory,
            "an ally's win still counts"
        );
        assert_eq!(verdict(Some(Red), Some(Blue), |_| false), Verdict::Defeat);
        assert_eq!(verdict(None, Some(Blue), |_| false), Verdict::Draw);
        assert_eq!(
            verdict(Some(Yellow), None, |_| false),
            Verdict::Announced(Yellow)
        );
    }

    #[test]
    fn end_view_names_the_reason_and_carries_every_tribes_count() {
        use TribeId::{Blue, Red};
        let view = end_view(
            Verdict::Victory,
            Reason::Armageddon,
            vec![(Blue, 5), (Red, 0)],
        );
        assert_eq!(view.headline, "Victory");
        assert!(view.subtext.contains("Armageddon"));
        assert_eq!(view.tribes, vec![(Blue, 5), (Red, 0)]);
        let why = |v| end_view(v, Reason::Eliminated, Vec::new()).subtext;
        assert_eq!(why(Verdict::Victory), t("end-eliminated"));
        assert_eq!(why(Verdict::Defeat), t("end-wiped-out"), "ours, not theirs");
    }

    #[test]
    fn space_opens_the_end_dialog_once_over_or_leaves_the_tutorial() {
        use crate::keymap::SpaceAction::{Other, SkipFlyby, TurnPlan};
        assert_eq!(end_step(false, Other, false), None, "still playing");
        assert_eq!(end_step(true, TurnPlan, false), None, "the plan first");
        assert_eq!(end_step(true, SkipFlyby, false), None, "the flyby first");
        assert_eq!(end_step(true, Other, false), Some(EndStep::Dialog));
        assert_eq!(end_step(true, Other, true), Some(EndStep::Leave));
        assert_eq!(hint_line("Victory"), "Victory - press Space to continue");
    }
}
