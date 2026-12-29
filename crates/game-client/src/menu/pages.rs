//! The menus' page tree (rev/menus.md "Front-end menus", ours trimmed to what we have): what each page
//! lists, from the page and what the menus know (`Context`). Pure: both looks draw these entries.

use super::Start;
use crate::audio_mix::{Channel, Mixer, Slot};
use crate::game_speed::GameSpeed;
use crate::levels::{LevelEntry, LevelFilter, entry_focus};
use crate::savegame::Listed;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Page {
    Main,
    /// The campaign's levels and ours (`Context::levels`), the campaign's not reached yet locked.
    Levels,
    Sandbox,
    /// In a game; its entries follow `Context::pause`.
    Paused,
    /// The options' Sound tab.
    OptionsSound,
    /// The options' Game tab.
    OptionsGame,
    /// The shortcuts of the keymap in use (`keymap::shortcut_lines`).
    Shortcuts,
    ConfirmLeave,
    ConfirmRestart,
    ConfirmQuit,
    /// F8 in a game: the quick save in its place, or back to the game.
    ConfirmQuickLoad,
    /// New game before the tutorial was ever started: play it first, or the campaign (`Context::offer_tutorial`).
    ConfirmTutorial,
    /// The saves to load (`Context::saves`).
    LoadGame,
    /// A new save or one to overwrite.
    SaveGame,
    /// The saves again, to delete one.
    DeleteSave,
    /// Over the save at this index of `Context::saves`?
    ConfirmOverwrite(usize),
    /// Delete the save at this index?
    ConfirmDelete(usize),
    /// The new save's name, typed.
    NameSave,
    /// Who made the game and its free assets (`CREDITS`).
    Credits,
    /// Over the main menu at launch without the original's files: own the game (`NOTICE`).
    Notice,
}

impl Page {
    pub fn is_options(self) -> bool {
        matches!(self, Page::OptionsSound | Page::OptionsGame)
    }

    /// A Yes/No page: Y and N answer it.
    pub fn is_confirm(self) -> bool {
        matches!(
            self,
            Page::ConfirmLeave
                | Page::ConfirmRestart
                | Page::ConfirmQuit
                | Page::ConfirmQuickLoad
                | Page::ConfirmTutorial
                | Page::ConfirmOverwrite(_)
                | Page::ConfirmDelete(_)
        )
    }

    pub fn lists_saves(self) -> bool {
        matches!(
            self,
            Page::Main | Page::LoadGame | Page::SaveGame | Page::DeleteSave
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Start(Start),
    /// The tutorial prompt first while it is offered (`Context::offer_tutorial`), else `Campaign`.
    NewGame,
    /// The level page, or the current level straight away when it has nothing to list.
    Campaign,
    /// The level at this index of `LevelList::files`, as a new game.
    PlayLevel(usize),
    /// Which levels the level page lists.
    Filter,
    /// The tutorial level (`Context::tutorial`).
    Tutorial,
    /// The current game again, as it started.
    Restart,
    Open(Page),
    /// Another page in place of this one (an options tab): Back still goes to the page under it.
    Switch(Page),
    Back,
    Resume,
    ToggleDev,
    ToggleHealthBars,
    ToggleTooltips,
    ToggleAutosave,
    /// The language of the texts (`language::PlayerLanguage`).
    Language,
    Speed,
    Volume(Slot),
    ToggleMuteAll,
    Leave,
    Quit,
    /// The original's shop page (`SHOP_URL`), in the browser.
    OpenShop,
    /// The listed save at this index.
    Load(usize),
    QuickLoad,
    /// Over the listed save at this index.
    Overwrite(usize),
    Delete(usize),
    /// The saves listed `SAVES_SHOWN` on (older), or back.
    TurnSaves {
        older: bool,
    },
    /// Under the typed name.
    SaveTyped,
    /// A line that does nothing and is skipped by the focus (a locked level, a save this version cannot load).
    Inert,
    /// The active tab's name: skipped by the focus, drawn as a title.
    Label,
}

impl Action {
    pub fn focusable(self) -> bool {
        !matches!(self, Action::Inert | Action::Label)
    }

    /// An options tab (the active one a `Label`, the others `Switch`).
    pub fn is_tab(self) -> bool {
        matches!(self, Action::Label | Action::Switch(_))
    }
}

/// Which pause menu a game gets: the original's short one (no saves) for the tutorial, Restart unless it was loaded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PauseKind {
    pub restart: bool,
    pub saves: bool,
}

impl Default for PauseKind {
    fn default() -> Self {
        PauseKind {
            restart: false,
            saves: true,
        }
    }
}

pub fn pause_kind(start: Option<Start>, tutorial: bool) -> PauseKind {
    match start {
        Some(Start::Saved) | None => PauseKind::default(),
        Some(_) => PauseKind {
            restart: true,
            saves: !tutorial,
        },
    }
}

/// What the pages list besides their fixed entries.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Context {
    pub saves: Vec<Listed>,
    /// The first save listed, a multiple of `SAVES_SHOWN`.
    pub saves_from: usize,
    /// The main menu opens with the last save: our look only, the original's menu has no such entry.
    pub continues: bool,
    pub levels: Vec<LevelEntry>,
    pub filter: LevelFilter,
    /// The generated map the level page ends with, without the original's levels: its index past `LevelList::files`.
    pub generated: Option<usize>,
    /// The tutorial's index in `LevelList::files`: the main menu offers it when there is one.
    pub tutorial: Option<usize>,
    /// New game asks about the tutorial first: there is one and it was never started (`levels::TutorialOffered`).
    pub offer_tutorial: bool,
    pub pause: PauseKind,
}

impl Context {
    pub fn has_levels(&self) -> bool {
        !self.levels.is_empty() || self.generated.is_some()
    }

    /// The save the main menu's Continue loads: the newest one.
    pub fn last_save(&self) -> Option<&Listed> {
        self.saves
            .first()
            .filter(|s| self.continues && s.loadable())
    }

    /// Whether both the original's levels and ours are there to choose between.
    fn filters(&self) -> bool {
        let ours = |l: &LevelEntry| l.number.is_none();
        self.levels.iter().any(ours) && !self.levels.iter().all(ours)
    }

    fn shown_levels(&self) -> Vec<&LevelEntry> {
        self.levels
            .iter()
            .filter(|l| !self.filters() || self.filter.shows(l))
            .collect()
    }

    /// The level page's entry to open on.
    pub fn level_focus(&self) -> usize {
        usize::from(self.filters()) + entry_focus(&self.shown_levels())
    }

    /// The briefing of the level `action` plays, if it has one.
    pub fn briefing(&self, action: Action) -> Option<&str> {
        let Action::PlayLevel(i) = action else {
            return None;
        };
        let level = self.levels.iter().find(|l| l.index == i)?;
        Some(level.briefing.as_str()).filter(|b| !b.is_empty())
    }
}

/// The credits page's lines: ours, and the free assets' authors and licences (assets/CREDITS.md has them in full).
pub const CREDITS: [&str; 11] = [
    "Open Populous, by its contributors",
    "Code: AGPL-3.0-or-later",
    "Characters, trees: Quaternius, CC0 1.0",
    "Buildings, levels: Open Populous contributors, CC0 1.0",
    "Sea, clouds, wood pile: Open Populous contributors, CC0 1.0",
    "Menu picture, panel icons: Open Populous contributors, LGPL-2.1",
    "Font: Fira Mono by Mozilla, OFL 1.1",
    "Built with Bevy and Rust",
    "A fan project, not affiliated with the original's makers",
    "The original's files are read from your own install only",
    "Full list: assets/CREDITS.md",
];

/// Where the notice sends to buy the original.
pub const SHOP_URL: &str = "https://www.gog.com/en/game/populous";

/// The notice's paragraphs, over its link and Continue.
pub const NOTICE: [&str; 3] = [
    "This game is a port of the Populous engine. You should own the original game to play it.",
    "A fan project, not affiliated with or endorsed by Bullfrog or Electronic Arts, who own Populous. None of the \
     original's files are included.",
    "You can buy the original here:",
];
/// The notice's entry selected when it opens: Continue, not the link.
pub const NOTICE_FOCUS: usize = 1;

/// The most saves a page lists at once, newest first; "Older saves..." and "Newer saves..." turn to the others.
pub const SAVES_SHOWN: usize = 12;

pub fn title(page: Page) -> &'static str {
    match page {
        Page::Main => "Open Populous",
        Page::Levels => "New game",
        Page::Sandbox => "Sandbox",
        Page::Paused => "Paused",
        Page::OptionsSound | Page::OptionsGame => "Options",
        Page::Shortcuts => "Shortcuts",
        Page::ConfirmLeave => "Leave this game?",
        Page::ConfirmRestart => "Restart this game?",
        Page::ConfirmQuit => "Quit?",
        Page::ConfirmQuickLoad => "Do you want to load the quick save?",
        Page::ConfirmTutorial => "First time here? Play the tutorial?",
        Page::LoadGame => "Load game",
        Page::SaveGame => "Save game",
        Page::DeleteSave => "Delete a save",
        Page::ConfirmOverwrite(_) => "Write over this save?",
        Page::ConfirmDelete(_) => "Delete this save?",
        Page::NameSave => "Name the save",
        Page::Credits => "Credits",
        Page::Notice => "Before you play",
    }
}

fn line(text: &str, action: Action) -> (String, Action) {
    (text.to_string(), action)
}

fn tabs(active: Page) -> [(String, Action); 2] {
    let tab = |text, page| {
        line(
            text,
            if page == active {
                Action::Label
            } else {
                Action::Switch(page)
            },
        )
    };
    [
        tab("Sound", Page::OptionsSound),
        tab("Game", Page::OptionsGame),
    ]
}

fn confirm(yes: Action) -> Vec<(String, Action)> {
    vec![line("Yes", yes), line("No", Action::Back)]
}

pub fn entries(page: Page, ctx: &Context) -> Vec<(String, Action)> {
    let back = line("Back", Action::Back);
    let saves = ctx
        .saves
        .iter()
        .enumerate()
        .skip(ctx.saves_from)
        .take(SAVES_SHOWN);
    let turn = [
        (ctx.saves_from > 0).then(|| line("Newer saves...", Action::TurnSaves { older: false })),
        (ctx.saves_from + SAVES_SHOWN < ctx.saves.len())
            .then(|| line("Older saves...", Action::TurnSaves { older: true })),
    ];
    let turn = turn.into_iter().flatten();
    match page {
        Page::Main => {
            let mut out = Vec::new();
            out.extend(ctx.last_save().map(|_| line("Continue", Action::Load(0))));
            out.push(line("New game", Action::NewGame));
            out.extend(ctx.tutorial.map(|_| line("Tutorial", Action::Tutorial)));
            out.extend([
                line("Load game", Action::Open(Page::LoadGame)),
                line("Sandbox", Action::Open(Page::Sandbox)),
                line("Options", Action::Open(Page::OptionsSound)),
                line("Credits", Action::Open(Page::Credits)),
                line("Quit", Action::Open(Page::ConfirmQuit)),
            ]);
            out
        }
        Page::Levels => {
            let tagged = ctx.filters();
            let show = format!("Show: {}", ctx.filter.label());
            let mut out = Vec::new();
            out.extend(tagged.then_some((show, Action::Filter)));
            out.extend(ctx.shown_levels().iter().map(|l| {
                let action = if l.available {
                    Action::PlayLevel(l.index)
                } else {
                    Action::Inert
                };
                (l.title(tagged), action)
            }));
            out.extend(
                ctx.generated
                    .map(|i| line("Random island", Action::PlayLevel(i))),
            );
            out.push(back);
            out
        }
        Page::Sandbox => {
            let sandboxes = [
                ("Walk", Start::SandboxWalk),
                ("Units", Start::SandboxUnits),
                ("Buildings", Start::SandboxBuildings),
                ("Worship", Start::SandboxWorship),
                ("Spells", Start::SandboxSpells),
                ("Vehicles", Start::SandboxVehicles),
                ("Bridge", Start::SandboxBridge),
                ("Whirlwind", Start::SandboxWhirlwind),
            ];
            let mut out: Vec<_> = sandboxes
                .iter()
                .map(|&(text, start)| line(text, Action::Start(start)))
                .collect();
            out.push(back);
            out
        }
        Page::Paused => {
            let mut out = vec![line("Resume", Action::Resume)];
            if ctx.pause.restart {
                out.push(line("Restart", Action::Open(Page::ConfirmRestart)));
            }
            if ctx.pause.saves {
                out.extend([
                    line("Save game", Action::Open(Page::SaveGame)),
                    line("Load game", Action::Open(Page::LoadGame)),
                ]);
            }
            out.extend([
                line("Options", Action::Open(Page::OptionsSound)),
                line("Main menu", Action::Open(Page::ConfirmLeave)),
            ]);
            out
        }
        Page::OptionsSound => {
            let mut out = vec![
                line("Master", Action::Volume(Slot::Master)),
                line("Music", Action::Volume(Slot::Channel(Channel::Music))),
                line("Fx", Action::Volume(Slot::Channel(Channel::Fx))),
                line("Mute all", Action::ToggleMuteAll),
            ];
            out.extend(tabs(page));
            out.push(back);
            out
        }
        Page::OptionsGame => {
            let mut out = vec![
                line("Game speed", Action::Speed),
                line("Dev mode", Action::ToggleDev),
                line("Health bars", Action::ToggleHealthBars),
                line("Tooltips", Action::ToggleTooltips),
                line("Autosave", Action::ToggleAutosave),
                line("Language", Action::Language),
                line("Shortcuts", Action::Open(Page::Shortcuts)),
            ];
            out.extend(tabs(page));
            out.push(back);
            out
        }
        Page::Shortcuts => vec![back],
        Page::ConfirmLeave => confirm(Action::Leave),
        Page::ConfirmRestart => confirm(Action::Restart),
        Page::ConfirmQuit => confirm(Action::Quit),
        Page::ConfirmQuickLoad => vec![line("Yes", Action::QuickLoad), line("No", Action::Resume)],
        Page::ConfirmTutorial => vec![line("Yes", Action::Tutorial), line("No", Action::Campaign)],
        Page::LoadGame if ctx.saves.is_empty() => vec![line("No saved games", Action::Inert), back],
        Page::LoadGame => saves
            .map(|(i, s)| {
                (
                    s.line(),
                    if s.loadable() {
                        Action::Load(i)
                    } else {
                        Action::Inert
                    },
                )
            })
            .chain(turn)
            .chain([
                line("Delete a save...", Action::Open(Page::DeleteSave)),
                back,
            ])
            .collect(),
        Page::DeleteSave => saves
            .map(|(i, s)| (s.line(), Action::Open(Page::ConfirmDelete(i))))
            .chain(turn)
            .chain([back])
            .collect(),
        Page::ConfirmOverwrite(i) => confirm(Action::Overwrite(i)),
        Page::ConfirmDelete(i) => confirm(Action::Delete(i)),
        Page::SaveGame => std::iter::once(line("New save...", Action::Open(Page::NameSave)))
            .chain(saves.map(|(i, s)| {
                (
                    format!("Over {}", s.line()),
                    Action::Open(Page::ConfirmOverwrite(i)),
                )
            }))
            .chain(turn)
            .chain([back])
            .collect(),
        Page::NameSave => vec![line("Save", Action::SaveTyped), back],
        Page::Notice => vec![
            line(SHOP_URL, Action::OpenShop),
            line("Continue", Action::Back),
        ],
        Page::Credits => CREDITS
            .iter()
            .map(|&text| line(text, Action::Inert))
            .chain([back])
            .collect(),
    }
}

/// The settings the entries show.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub dev: bool,
    pub health_bars: bool,
    pub tooltips: bool,
    pub autosave: bool,
    pub language: crate::language::Language,
    pub speed: GameSpeed,
    pub mixer: Mixer,
}

fn on_off(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

/// An entry's text; a setting reads "Name: value".
pub fn label((name, action): (&str, Action), shown: &Shown) -> String {
    match action {
        Action::ToggleDev => format!("{name}: {}", on_off(shown.dev)),
        Action::ToggleHealthBars => format!("{name}: {}", on_off(shown.health_bars)),
        Action::ToggleTooltips => format!("{name}: {}", on_off(shown.tooltips)),
        Action::ToggleAutosave => format!("{name}: {}", on_off(shown.autosave)),
        Action::Language => format!("{name}: {}", shown.language.name()),
        Action::Speed => format!("{name}: x{}", shown.speed.times),
        Action::Volume(slot) => format!("{name}: {}%", shown.mixer.level(slot).percent()),
        Action::ToggleMuteAll => format!("{name}: {}", on_off(shown.mixer.mute_all)),
        _ => name.to_string(),
    }
}

/// The Sound tab's note when nothing can be heard whatever the settings.
pub fn device_note(device: bool, muted_by_flag: bool) -> Option<&'static str> {
    match (device, muted_by_flag) {
        (true, _) => None,
        (false, true) => Some("Audio device off (--mute)"),
        (false, false) => Some("Audio device off"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio_mix::Level;

    fn names(page: Page, ctx: &Context) -> Vec<String> {
        entries(page, ctx).into_iter().map(|e| e.0).collect()
    }

    #[test]
    fn the_credits_are_read_only_lines_then_back_and_name_every_asset_author() {
        let e = entries(Page::Credits, &Context::default());
        assert_eq!(e.len(), CREDITS.len() + 1);
        assert!(e[..CREDITS.len()].iter().all(|(_, a)| *a == Action::Inert));
        assert_eq!(e.last().unwrap().1, Action::Back);
        let file = include_str!("../../../../assets/CREDITS.md");
        for author in ["Quaternius", "Open Populous contributors"] {
            assert!(file.contains(author) && CREDITS.iter().any(|l| l.contains(author)));
        }
    }

    #[test]
    fn the_main_menu_follows_the_original_without_multiplayer() {
        assert_eq!(
            names(Page::Main, &Context::default()),
            [
                "New game",
                "Load game",
                "Sandbox",
                "Options",
                "Credits",
                "Quit"
            ]
        );
        let ctx = Context {
            tutorial: Some(3),
            ..Context::default()
        };
        assert_eq!(
            names(Page::Main, &ctx)[1],
            "Tutorial",
            "only when the install has it"
        );
    }

    fn level(number: Option<u8>, name: &str, index: usize) -> LevelEntry {
        LevelEntry {
            number,
            name: name.into(),
            index,
            available: true,
            ..LevelEntry::default()
        }
    }

    #[test]
    fn the_level_page_filters_only_when_there_are_both_kinds() {
        let mut ctx = Context {
            levels: vec![level(Some(1), "", 0), level(None, "Bay", 4)],
            ..Context::default()
        };
        assert_eq!(
            names(Page::Levels, &ctx),
            ["Show: All", "Level 1", "Bay (custom)", "Back"]
        );
        assert_eq!(ctx.level_focus(), 1, "past the filter");
        ctx.filter = LevelFilter::Custom;
        assert_eq!(
            names(Page::Levels, &ctx),
            ["Show: Custom", "Bay (custom)", "Back"]
        );
        ctx.levels.pop();
        assert_eq!(
            names(Page::Levels, &ctx),
            ["Level 1", "Back"],
            "nothing hidden by a filter not shown"
        );
    }

    #[test]
    fn without_the_original_our_levels_then_a_random_island() {
        let mut ctx = Context {
            levels: vec![level(None, "Bay", 0)],
            generated: Some(1),
            ..Context::default()
        };
        ctx.levels[0].briefing = "Cross it".into();
        assert_eq!(names(Page::Levels, &ctx), ["Bay", "Random island", "Back"]);
        let e = entries(Page::Levels, &ctx);
        assert_eq!(e[1].1, Action::PlayLevel(1));
        assert_eq!(ctx.briefing(e[0].1), Some("Cross it"));
        assert_eq!((ctx.briefing(e[1].1), ctx.briefing(e[2].1)), (None, None));
        assert_eq!(ctx.level_focus(), 0);
        ctx.levels.clear();
        assert!(ctx.has_levels() && !Context::default().has_levels());
    }

    #[test]
    fn the_pause_menu_follows_the_game() {
        let pause = |start, tutorial| {
            names(
                Page::Paused,
                &Context {
                    pause: pause_kind(start, tutorial),
                    ..Context::default()
                },
            )
        };
        assert_eq!(
            pause(Some(Start::NewGame), false),
            [
                "Resume",
                "Restart",
                "Save game",
                "Load game",
                "Options",
                "Main menu"
            ]
        );
        assert_eq!(
            pause(Some(Start::NewGame), true),
            ["Resume", "Restart", "Options", "Main menu"],
            "the tutorial's short menu"
        );
        assert_eq!(
            pause(Some(Start::Saved), false),
            ["Resume", "Save game", "Load game", "Options", "Main menu"]
        );
        assert_eq!(pause(Some(Start::SandboxWalk), false)[1], "Restart");
    }

    #[test]
    fn options_tabs_show_the_active_one_as_a_label() {
        let sound = entries(Page::OptionsSound, &Context::default());
        assert_eq!(
            sound
                .iter()
                .filter(|e| e.1.is_tab())
                .map(|e| e.1)
                .collect::<Vec<_>>(),
            [Action::Label, Action::Switch(Page::OptionsGame)]
        );
        let game = entries(Page::OptionsGame, &Context::default());
        assert_eq!(
            game.iter()
                .filter(|e| e.1.is_tab())
                .map(|e| e.1)
                .collect::<Vec<_>>(),
            [Action::Switch(Page::OptionsSound), Action::Label]
        );
        assert!(
            !Action::Label.focusable() && !Action::Inert.focusable() && Action::Back.focusable()
        );
    }

    #[test]
    fn settings_read_name_and_value() {
        let mixer = Mixer {
            music: Level::new(60),
            mute_all: true,
            ..Mixer::default()
        };
        let shown = Shown {
            dev: true,
            health_bars: false,
            tooltips: true,
            autosave: false,
            language: crate::language::Language::French,
            speed: GameSpeed {
                paused: false,
                times: 4,
            },
            mixer,
        };
        assert_eq!(
            label(("Dev mode", Action::ToggleDev), &shown),
            "Dev mode: on"
        );
        assert_eq!(
            label(("Health bars", Action::ToggleHealthBars), &shown),
            "Health bars: off"
        );
        assert_eq!(
            label(("Language", Action::Language), &shown),
            "Language: Français"
        );
        assert_eq!(
            label(("Game speed", Action::Speed), &shown),
            "Game speed: x4"
        );
        assert_eq!(
            label(
                ("Music", Action::Volume(Slot::Channel(Channel::Music))),
                &shown
            ),
            "Music: 60%"
        );
        assert_eq!(
            label(("Mute all", Action::ToggleMuteAll), &shown),
            "Mute all: on"
        );
        assert_eq!(label(("Resume", Action::Resume), &shown), "Resume");
        assert_eq!(device_note(true, false), None);
        assert_eq!(device_note(false, true), Some("Audio device off (--mute)"));
    }

    fn listed(name: &str, loadable: bool) -> Listed {
        let header = crate::savegame::Header {
            level: "Level 2".into(),
            level_file: None,
            tick: 5,
            saved_at_secs: 0,
            checksum: 0,
            progress: crate::levels::Progress::default(),
        };
        Listed {
            name: name.into(),
            path: format!("/s/{name}.opsave").into(),
            header: if loadable {
                Ok(header)
            } else {
                Err("other version".into())
            },
        }
    }

    #[test]
    fn the_main_menu_opens_with_the_last_save() {
        let mut ctx = Context {
            saves: vec![listed("mine", true)],
            continues: true,
            ..Context::default()
        };
        let first = |ctx: &Context| entries(Page::Main, ctx).remove(0);
        assert_eq!(first(&ctx), ("Continue".into(), Action::Load(0)));
        ctx.continues = false;
        assert_eq!(first(&ctx).1, Action::NewGame, "not in the original's look");
        ctx.continues = true;
        ctx.saves = vec![listed("old", false)];
        assert_eq!(first(&ctx).1, Action::NewGame, "none this version can load");
    }

    #[test]
    fn save_pages_list_the_saves_the_unloadable_ones_inert() {
        assert_eq!(
            entries(Page::LoadGame, &Context::default()),
            vec![
                line("No saved games", Action::Inert),
                line("Back", Action::Back)
            ]
        );
        let ctx = Context {
            saves: vec![listed("mine", true), listed("old", false)],
            ..Context::default()
        };
        assert_eq!(
            names(Page::LoadGame, &ctx),
            [
                "mine  -  Level 2, 1970-01-01 00:00",
                "old  (other version)",
                "Delete a save...",
                "Back"
            ]
        );
        assert_eq!(entries(Page::LoadGame, &ctx)[1].1, Action::Inert);
        assert_eq!(
            entries(Page::SaveGame, &ctx)[1],
            line(
                "Over mine  -  Level 2, 1970-01-01 00:00",
                Action::Open(Page::ConfirmOverwrite(0))
            )
        );
        assert_eq!(
            entries(Page::ConfirmOverwrite(0), &ctx)[0].1,
            Action::Overwrite(0)
        );
        assert_eq!(
            entries(Page::DeleteSave, &ctx)[1].1,
            Action::Open(Page::ConfirmDelete(1)),
            "one that cannot be loaded can be deleted"
        );
        let mut many = Context {
            saves: (0..30).map(|i| listed(&format!("s{i}"), true)).collect(),
            ..Context::default()
        };
        let turns = |ctx: &Context| {
            let names = names(Page::SaveGame, ctx);
            (
                names.len(),
                names.iter().any(|n| n == "Newer saves..."),
                names.iter().any(|n| n == "Older saves..."),
            )
        };
        assert_eq!(turns(&many), (SAVES_SHOWN + 3, false, true));
        many.saves_from = SAVES_SHOWN;
        assert_eq!(turns(&many), (SAVES_SHOWN + 4, true, true));
        assert_eq!(
            entries(Page::DeleteSave, &many)[0].1,
            Action::Open(Page::ConfirmDelete(SAVES_SHOWN))
        );
        many.saves_from = 2 * SAVES_SHOWN;
        assert_eq!(turns(&many), (6 + 3, true, false));
    }

    #[test]
    fn confirmations_say_yes_then_no() {
        assert_eq!(
            entries(Page::ConfirmQuit, &Context::default()),
            vec![line("Yes", Action::Quit), line("No", Action::Back)]
        );
        assert_eq!(
            entries(Page::ConfirmRestart, &Context::default())[0].1,
            Action::Restart
        );
        assert_eq!(
            entries(Page::ConfirmLeave, &Context::default())[0].1,
            Action::Leave
        );
        assert_eq!(
            entries(Page::ConfirmQuickLoad, &Context::default()),
            vec![line("Yes", Action::QuickLoad), line("No", Action::Resume)]
        );
    }
}
