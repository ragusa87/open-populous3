//! Moving through the menus (rev/menus.md "Front-end menus", "Input"): pure, no drawing. One selection, always lit:
//! the mouse moved over an entry selects it, Up/Down move it from there, a click or Enter picks it [ours: the
//! original keeps a mouse mode apart from the keyboard focus]. Each page remembers its selection between visits, but the
//! Yes/No ones: always on Yes, on No for deleting.

use super::Start;
use super::pages::{Action, Context, NOTICE_FOCUS, Page, SAVES_SHOWN, entries};
use crate::audio_mix::{Level, Slot};
use std::collections::BTreeMap;

/// What picking an entry leads to outside the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Start(Start),
    /// The intro movie, over the level page just opened.
    Intro,
    PlayLevel(usize),
    Restart,
    Resume,
    ToggleDev,
    ToggleHealthBars,
    ToggleTooltips,
    ToggleAutosave,
    /// The language one step on, or back.
    CycleLanguage {
        back: bool,
    },
    /// The game speed one step on, or back.
    CycleSpeed {
        back: bool,
    },
    CycleVolume(Slot),
    /// A volume up or down by this many percent.
    StepVolume(Slot, i32),
    ToggleMuteAll,
    /// The level page's filter one step on, or back.
    CycleFilter {
        back: bool,
    },
    /// Leave the game for the main menu.
    Leave,
    Quit,
    OpenShop,
    Load(usize),
    QuickLoad,
    Overwrite(usize),
    Delete(usize),
    SaveTyped,
}

/// One input to the menus, from the keyboard or the mouse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavInput {
    Up,
    Down,
    /// Left / Right: a value one step back / on; on the level page, the focus sideways.
    Left,
    Right,
    Activate,
    /// Esc: the page's back action.
    Back,
    /// The mouse moved (mouse mode), over this entry or none.
    Hover(Option<usize>),
    Click(usize),
    /// A value one step back.
    RightClick(usize),
    /// Y or N on a Yes/No page.
    Answer(bool),
}

#[derive(bevy::prelude::Resource, Debug, Clone, PartialEq)]
pub struct MenuNav {
    stack: Vec<Page>,
    focus: BTreeMap<Page, usize>,
    pub ctx: Context,
    /// How the last save or load went, under the title.
    pub note: Option<String>,
}

impl Default for MenuNav {
    fn default() -> Self {
        MenuNav::at(Page::Main)
    }
}

impl MenuNav {
    pub fn at(page: Page) -> Self {
        MenuNav::with_stack(vec![page])
    }

    /// The main menu under its notice.
    pub fn with_notice() -> Self {
        let mut nav = MenuNav::with_stack(vec![Page::Main, Page::Notice]);
        nav.set_focus(NOTICE_FOCUS);
        nav
    }

    /// Pages open, root first.
    pub fn with_stack(stack: Vec<Page>) -> Self {
        MenuNav {
            stack,
            focus: BTreeMap::new(),
            ctx: Context::default(),
            note: None,
        }
    }

    pub fn page(&self) -> Page {
        *self.stack.last().unwrap_or(&Page::Main)
    }

    /// How many pages are open.
    pub fn depth(&self) -> usize {
        self.stack.len()
    }

    pub fn root(&self) -> Page {
        *self.stack.first().unwrap_or(&Page::Main)
    }

    pub fn entries(&self) -> Vec<(String, Action)> {
        entries(self.page(), &self.ctx)
    }

    /// The focused entry: the one remembered for this page, else its first focusable one (No for deleting).
    pub fn focus(&self) -> usize {
        let entries = self.entries();
        let first = match self.page() {
            Page::ConfirmDelete(_) => 1,
            _ => entries.iter().position(|e| e.1.focusable()).unwrap_or(0),
        };
        match self.focus.get(&self.page()) {
            Some(&i) if entries.get(i).is_some_and(|e| e.1.focusable()) => i,
            _ => first,
        }
    }

    pub fn set_focus(&mut self, i: usize) {
        if self.entries().get(i).is_some_and(|e| e.1.focusable()) {
            self.focus.insert(self.page(), i);
        }
    }

    /// The entry drawn highlighted: the active one, last hovered or moved to by a key.
    pub fn highlighted(&self) -> Option<usize> {
        Some(self.focus())
    }

    /// The focus `delta` focusable entries on, wrapping.
    fn step(&mut self, delta: i32) {
        let entries = self.entries();
        let n = entries.len() as i32;
        if !entries.iter().any(|e| e.1.focusable()) {
            return;
        }
        let mut i = self.focus() as i32;
        for _ in 0..delta.unsigned_abs() {
            loop {
                i = (i + delta.signum()).rem_euclid(n);
                if entries[i as usize].1.focusable() {
                    break;
                }
            }
        }
        self.set_focus(i as usize);
    }

    pub fn input(&mut self, input: NavInput) -> Option<Outcome> {
        match input {
            NavInput::Up | NavInput::Down => {
                self.step(if input == NavInput::Up { -1 } else { 1 });
                None
            }
            NavInput::Left | NavInput::Right => {
                let delta = if input == NavInput::Left { -1 } else { 1 };
                let on_filter = self.entries()[self.focus()].1 == Action::Filter;
                if self.page() == Page::Levels && !on_filter {
                    self.step(delta);
                    return None;
                }
                self.value_step(self.focus(), delta)
            }
            NavInput::Activate => self.activate(self.focus()),
            NavInput::Back => {
                if self.back() {
                    None
                } else {
                    escape_outcome(self.page())
                }
            }
            NavInput::Hover(i) => {
                self.select(i);
                None
            }
            NavInput::Click(i) => {
                self.select(Some(i));
                self.activate(i)
            }
            NavInput::RightClick(i) => {
                self.select(Some(i));
                self.value_step(i, -1)
            }
            NavInput::Answer(yes) if self.page().is_confirm() => self.activate(usize::from(!yes)),
            NavInput::Answer(_) => None,
        }
    }

    fn activate(&mut self, i: usize) -> Option<Outcome> {
        let action = self.entries().get(i)?.1;
        if !action.focusable() {
            return None;
        }
        match action {
            Action::Start(s) => Some(Outcome::Start(s)),
            Action::NewGame if self.ctx.offer_tutorial && self.ctx.tutorial.is_some() => {
                self.open(Page::ConfirmTutorial);
                None
            }
            Action::NewGame | Action::Campaign if !self.ctx.has_levels() => {
                Some(Outcome::Start(Start::NewGame))
            }
            Action::NewGame | Action::Campaign => {
                if self.page() == Page::ConfirmTutorial {
                    self.stack.pop();
                }
                self.open_levels();
                Some(Outcome::Intro)
            }
            Action::PlayLevel(i) => Some(Outcome::PlayLevel(i)),
            Action::Filter => Some(Outcome::CycleFilter { back: false }),
            Action::Tutorial => self.ctx.tutorial.map(Outcome::PlayLevel),
            Action::Restart => Some(Outcome::Restart),
            Action::Open(p) => {
                self.open(p);
                None
            }
            Action::Switch(p) => {
                self.stack.pop();
                self.open(p);
                None
            }
            Action::Back => {
                self.back();
                None
            }
            Action::Resume => Some(Outcome::Resume),
            Action::ToggleDev => Some(Outcome::ToggleDev),
            Action::ToggleHealthBars => Some(Outcome::ToggleHealthBars),
            Action::ToggleTooltips => Some(Outcome::ToggleTooltips),
            Action::ToggleAutosave => Some(Outcome::ToggleAutosave),
            Action::Speed => Some(Outcome::CycleSpeed { back: false }),
            Action::Language => Some(Outcome::CycleLanguage { back: false }),
            Action::Volume(slot) => Some(Outcome::CycleVolume(slot)),
            Action::ToggleMuteAll => Some(Outcome::ToggleMuteAll),
            Action::Leave => Some(Outcome::Leave),
            Action::Quit => Some(Outcome::Quit),
            Action::OpenShop => Some(Outcome::OpenShop),
            Action::Load(i) => Some(Outcome::Load(i)),
            Action::QuickLoad => Some(Outcome::QuickLoad),
            Action::Overwrite(i) => Some(Outcome::Overwrite(i)),
            Action::Delete(i) => Some(Outcome::Delete(i)),
            Action::TurnSaves { older } => {
                let from = self.ctx.saves_from;
                self.ctx.saves_from = if older {
                    from + SAVES_SHOWN
                } else {
                    from.saturating_sub(SAVES_SHOWN)
                };
                self.focus.remove(&self.page());
                None
            }
            Action::SaveTyped => Some(Outcome::SaveTyped),
            Action::Inert | Action::Label => None,
        }
    }

    /// A value one step back (`delta` < 0) or on; a toggle flips either way.
    fn value_step(&self, i: usize, delta: i32) -> Option<Outcome> {
        match self.entries().get(i)?.1 {
            Action::Speed => Some(Outcome::CycleSpeed { back: delta < 0 }),
            Action::Language => Some(Outcome::CycleLanguage { back: delta < 0 }),
            Action::Volume(slot) => Some(Outcome::StepVolume(slot, delta.signum() * Level::STEP)),
            Action::ToggleDev => Some(Outcome::ToggleDev),
            Action::ToggleHealthBars => Some(Outcome::ToggleHealthBars),
            Action::ToggleTooltips => Some(Outcome::ToggleTooltips),
            Action::ToggleAutosave => Some(Outcome::ToggleAutosave),
            Action::ToggleMuteAll => Some(Outcome::ToggleMuteAll),
            Action::Filter => Some(Outcome::CycleFilter { back: delta < 0 }),
            _ => None,
        }
    }

    /// The entry under the mouse becomes the selection, if it takes one.
    fn select(&mut self, i: Option<usize>) {
        if let Some(i) = i.filter(|&i| self.entries().get(i).is_some_and(|e| e.1.focusable())) {
            self.set_focus(i);
        }
    }

    pub fn open(&mut self, page: Page) {
        if page.is_confirm() {
            self.focus.remove(&page);
        }
        self.stack.push(page);
    }

    /// The level page over the current one, on the level to play next.
    pub fn open_levels(&mut self) {
        self.open(Page::Levels);
        self.set_focus(self.ctx.level_focus());
    }

    /// The briefing of the level under the focus.
    pub fn briefing(&self) -> Option<&str> {
        let action = self.entries().get(self.focus())?.1;
        self.ctx.briefing(action)
    }

    /// Back to the page under this one (its focus as it was); false on the root.
    pub fn back(&mut self) -> bool {
        if self.stack.len() <= 1 {
            return false;
        }
        self.stack.pop();
        true
    }

    pub fn back_to_root(&mut self) {
        self.stack.truncate(1);
    }
}

/// Esc on a root page: resumes a paused game (or one asked about the quick save) (the main menu leaves it to free the mouse).
pub fn escape_outcome(page: Page) -> Option<Outcome> {
    matches!(page, Page::Paused | Page::ConfirmQuickLoad).then_some(Outcome::Resume)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio_mix::Channel;
    use crate::levels::LevelEntry;

    fn press(nav: &mut MenuNav, inputs: &[NavInput]) -> Option<Outcome> {
        inputs.iter().fold(None, |_, &i| nav.input(i))
    }

    fn levels(available: &[bool]) -> Vec<LevelEntry> {
        available
            .iter()
            .enumerate()
            .map(|(i, &a)| LevelEntry {
                number: Some(i as u8 + 1),
                index: i + 10,
                available: a,
                ..LevelEntry::default()
            })
            .collect()
    }

    use NavInput::*;

    #[test]
    fn the_notice_is_dismissed_onto_the_main_menu_its_link_stays_on_it() {
        for dismiss in [Activate, Back] {
            let mut nav = MenuNav::with_notice();
            assert_eq!(nav.page(), Page::Notice);
            assert_eq!(nav.input(dismiss), None, "never the browser");
            assert_eq!((nav.page(), nav.depth()), (Page::Main, 1));
        }
        let mut nav = MenuNav::with_notice();
        assert_eq!(nav.input(Click(0)), Some(Outcome::OpenShop));
        assert_eq!(nav.page(), Page::Notice);
    }

    #[test]
    fn up_down_wrap_and_a_page_remembers_its_focus() {
        let mut nav = MenuNav::default();
        press(&mut nav, &[Up]);
        assert_eq!(nav.focus(), 5, "up from the first entry wraps to Quit");
        press(&mut nav, &[Down, Down, Down]);
        assert_eq!(nav.entries()[nav.focus()].0, "Sandbox");
        press(&mut nav, &[Activate, Down]);
        assert_eq!((nav.page(), nav.focus()), (Page::Sandbox, 1));
        press(&mut nav, &[Back]);
        assert_eq!(
            (nav.page(), nav.focus()),
            (Page::Main, 2),
            "the entry that opened it stays focused"
        );
        press(&mut nav, &[Activate]);
        assert_eq!(nav.focus(), 1, "the sandbox page kept its own focus");
        nav.back();
        assert!(!nav.back(), "nothing under the main page");
    }

    #[test]
    fn one_selection_the_mouse_moves_by_hovering_and_keys_move_on_from() {
        let mut nav = MenuNav::default();
        press(&mut nav, &[Down]);
        assert_eq!(nav.highlighted(), Some(1));
        nav.input(Hover(Some(3)));
        assert_eq!((nav.highlighted(), nav.focus()), (Some(3), 3));
        nav.input(Hover(None));
        assert_eq!(
            nav.highlighted(),
            Some(3),
            "over nothing: the last hovered stays lit"
        );
        nav.open(Page::OptionsSound);
        let before = nav.highlighted();
        nav.input(Hover(Some(4)));
        assert_eq!(
            nav.highlighted(),
            before,
            "the active tab's label does not take it"
        );
        nav.back();
        nav.input(Down);
        assert_eq!(
            nav.highlighted(),
            Some(4),
            "a key moves on from the hovered one"
        );
        assert_eq!(nav.input(Click(5)), None);
        assert_eq!(
            nav.page(),
            Page::ConfirmQuit,
            "a click acts on what it is over"
        );
        nav.input(Hover(Some(1)));
        assert_eq!(nav.input(Activate), None);
        assert_eq!(nav.page(), Page::Main, "Enter is the click: the hovered No");
    }

    #[test]
    fn the_focus_skips_inert_entries() {
        let mut nav = MenuNav::default();
        nav.ctx.levels = levels(&[true, false, true]);
        nav.open_levels();
        assert_eq!(nav.focus(), 0);
        nav.input(Down);
        assert_eq!(nav.focus(), 2, "a locked level is skipped");
        nav.input(Left);
        assert_eq!(nav.focus(), 0, "Left moves along the level grid");
        assert_eq!(nav.input(Click(1)), None, "a locked level does nothing");
        assert_eq!(nav.input(Activate), Some(Outcome::PlayLevel(10)));
    }

    #[test]
    fn new_game_opens_the_level_page_on_its_focus() {
        let mut nav = MenuNav::default();
        nav.ctx.levels = levels(&[true, true, false]);
        nav.ctx.levels[0].won = true;
        assert_eq!(
            nav.input(Activate),
            Some(Outcome::Intro),
            "the intro over it"
        );
        assert_eq!((nav.page(), nav.focus()), (Page::Levels, 1));
        assert_eq!(nav.input(Activate), Some(Outcome::PlayLevel(11)));
        assert_eq!(
            MenuNav::default().input(Activate),
            Some(Outcome::Start(Start::NewGame)),
            "no campaign: the current level"
        );
    }

    #[test]
    fn left_and_right_turn_the_filter_when_it_is_focused() {
        let mut nav = MenuNav::default();
        nav.ctx.levels = levels(&[true, true]);
        nav.ctx.levels[1].number = None;
        nav.ctx.levels[1].briefing = "Go".into();
        nav.open_levels();
        assert_eq!((nav.focus(), nav.briefing()), (1, None));
        nav.input(Right);
        assert_eq!((nav.focus(), nav.briefing()), (2, Some("Go")));
        press(&mut nav, &[Up, Up]);
        assert_eq!(nav.focus(), 0);
        assert_eq!(nav.input(Left), Some(Outcome::CycleFilter { back: true }));
        assert_eq!(
            nav.input(Activate),
            Some(Outcome::CycleFilter { back: false })
        );
    }

    #[test]
    fn the_tutorial_starts_its_level() {
        let mut nav = MenuNav::default();
        nav.ctx.tutorial = Some(7);
        assert_eq!(
            press(&mut nav, &[Down, Activate]),
            Some(Outcome::PlayLevel(7))
        );
    }

    #[test]
    fn new_game_offers_the_tutorial_until_it_was_started() {
        let mut nav = MenuNav::default();
        nav.ctx.tutorial = Some(7);
        nav.ctx.offer_tutorial = true;
        assert_eq!(nav.input(Activate), None);
        assert_eq!(nav.page(), Page::ConfirmTutorial);
        assert_eq!(nav.input(Answer(true)), Some(Outcome::PlayLevel(7)));
        let mut nav = MenuNav::default();
        nav.ctx.tutorial = Some(7);
        nav.ctx.offer_tutorial = true;
        nav.input(Activate);
        assert_eq!(
            nav.input(Answer(false)),
            Some(Outcome::Start(Start::NewGame)),
            "no: the campaign (here none, so the current level)"
        );
        let mut nav = MenuNav::default();
        nav.ctx.tutorial = Some(7);
        assert_eq!(nav.input(Activate), Some(Outcome::Start(Start::NewGame)));
    }

    #[test]
    fn values_step_both_ways_toggles_flip() {
        let mut nav = MenuNav::with_stack(vec![Page::Main, Page::OptionsSound]);
        let music = Slot::Channel(Channel::Music);
        nav.input(Down);
        assert_eq!(nav.input(Activate), Some(Outcome::CycleVolume(music)));
        assert_eq!(nav.input(Left), Some(Outcome::StepVolume(music, -10)));
        assert_eq!(nav.input(Right), Some(Outcome::StepVolume(music, 10)));
        assert_eq!(
            nav.input(RightClick(1)),
            Some(Outcome::StepVolume(music, -10)),
            "right click steps back"
        );
        assert_eq!(nav.input(RightClick(3)), Some(Outcome::ToggleMuteAll));
        assert_eq!(nav.input(RightClick(6)), None, "Back has no value");
    }

    #[test]
    fn options_tabs_switch_in_place() {
        let mut nav = MenuNav::default();
        press(&mut nav, &[Up, Up, Up, Activate]);
        assert_eq!(nav.page(), Page::OptionsSound);
        press(&mut nav, &[Up, Up]);
        assert_eq!(
            nav.entries()[nav.focus()].1,
            Action::Switch(Page::OptionsGame),
            "the active tab is skipped"
        );
        nav.input(Activate);
        assert_eq!(nav.page(), Page::OptionsGame);
        assert_eq!(
            nav.input(Activate),
            Some(Outcome::CycleSpeed { back: false })
        );
        assert_eq!(nav.input(Left), Some(Outcome::CycleSpeed { back: true }));
        nav.input(Back);
        assert_eq!(
            nav.page(),
            Page::Main,
            "Back leaves the options, whatever the tab"
        );
    }

    #[test]
    fn quitting_leaving_and_restarting_are_confirmed() {
        let mut nav = MenuNav::default();
        assert_eq!(press(&mut nav, &[Up, Activate]), None);
        assert_eq!(nav.page(), Page::ConfirmQuit);
        assert_eq!(press(&mut nav, &[Down, Activate]), None, "No goes back");
        assert_eq!(nav.page(), Page::Main);
        assert_eq!(
            press(&mut nav, &[Activate, Activate]),
            Some(Outcome::Quit),
            "back on Yes, whatever the last answer"
        );

        let mut paused = MenuNav::at(Page::Paused);
        paused.ctx.pause = super::super::pages::pause_kind(Some(Start::SandboxWalk), false);
        assert_eq!(
            paused.input(Activate),
            Some(Outcome::Resume),
            "Resume is first"
        );
        assert_eq!(
            press(&mut paused, &[Down, Activate, Activate]),
            Some(Outcome::Restart)
        );
        assert_eq!(
            press(&mut paused, &[Back, Up, Up, Activate, Activate]),
            Some(Outcome::Leave)
        );
    }

    #[test]
    fn deleting_always_opens_on_no() {
        let mut nav = MenuNav::with_stack(vec![Page::Paused, Page::LoadGame]);
        for _ in 0..2 {
            nav.open(Page::ConfirmDelete(1));
            assert_eq!(nav.entries()[nav.focus()].0, "No");
            assert_eq!(
                press(&mut nav, &[Up, Activate]),
                Some(Outcome::Delete(1)),
                "Yes is one key away, not remembered"
            );
            nav.back();
        }
        nav.open(Page::ConfirmDelete(1));
        assert_eq!(nav.input(Activate), None);
        assert_eq!(nav.page(), Page::LoadGame, "Enter alone deletes nothing");
    }

    #[test]
    fn y_and_n_answer_a_confirmation_only() {
        let mut nav = MenuNav::at(Page::ConfirmQuickLoad);
        assert_eq!(nav.input(Answer(true)), Some(Outcome::QuickLoad));
        assert_eq!(
            nav.input(Answer(false)),
            Some(Outcome::Resume),
            "No goes back to the game"
        );
        assert_eq!(nav.input(Back), Some(Outcome::Resume));
        let mut main = MenuNav::default();
        assert_eq!(main.input(Answer(true)), None);
        main.open(Page::ConfirmQuit);
        assert_eq!(main.input(Answer(false)), None);
        assert_eq!(main.page(), Page::Main);
    }

    #[test]
    fn escape_resumes_a_paused_game_only() {
        assert_eq!(MenuNav::at(Page::Paused).input(Back), Some(Outcome::Resume));
        assert_eq!(
            MenuNav::default().input(Back),
            None,
            "left to free the mouse"
        );
        let mut nav = MenuNav::with_stack(vec![Page::Paused, Page::Shortcuts]);
        assert_eq!(nav.input(Back), None);
        assert_eq!(nav.page(), Page::Paused);
    }

    #[test]
    fn the_save_flow() {
        let mut nav = MenuNav::with_stack(vec![Page::Paused, Page::SaveGame]);
        assert_eq!(nav.input(Activate), None);
        assert_eq!(nav.page(), Page::NameSave);
        assert_eq!(nav.input(Activate), Some(Outcome::SaveTyped));
        nav.open(Page::ConfirmOverwrite(3));
        assert_eq!(nav.input(Answer(false)), None);
        assert_eq!(nav.page(), Page::NameSave, "No goes back to the name");
        nav.open(Page::ConfirmOverwrite(3));
        assert_eq!(nav.input(Answer(true)), Some(Outcome::Overwrite(3)));
        nav.back_to_root();
        assert_eq!(nav.page(), Page::Paused);
    }
}
