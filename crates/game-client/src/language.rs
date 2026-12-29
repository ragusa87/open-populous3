//! The player's language: a setting (Options > Game), or `--language=<code>` for one run (docs/specs/language.md "The
//! player's language"). It picks the original's `langNN.dat`, menu font, logo and intro, and our levels' `.ftl` texts;
//! what a language lacks is read in English. Our own interface has its texts in `texts`.

use crate::world::LevelList;
use bevy::prelude::*;
use pop3_format::language::Language as Texts;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    English,
    French,
    German,
    Spanish,
    Swedish,
    Dutch,
    Polish,
}

impl Language {
    pub const ALL: [Language; 7] = [
        Language::English,
        Language::French,
        Language::German,
        Language::Spanish,
        Language::Swedish,
        Language::Dutch,
        Language::Polish,
    ];

    /// Its ISO 639-1 code: the name of our `.ftl` files, the setting and the flag.
    pub fn code(self) -> &'static str {
        match self {
            Language::English => "en",
            Language::French => "fr",
            Language::German => "de",
            Language::Spanish => "es",
            Language::Swedish => "sv",
            Language::Dutch => "nl",
            Language::Polish => "pl",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        let code = code.trim().to_ascii_lowercase();
        Language::ALL.into_iter().find(|l| l.code() == code)
    }

    /// The number of the original's `langNN.dat`.
    pub fn number(self) -> u8 {
        match self {
            Language::English => 0,
            Language::French => 1,
            Language::German => 2,
            Language::Spanish => 4,
            Language::Swedish => 5,
            Language::Dutch => 6,
            Language::Polish => 7,
        }
    }

    /// What its speakers call it.
    pub fn name(self) -> &'static str {
        match self {
            Language::English => "English",
            Language::French => "Fran\u{e7}ais",
            Language::German => "Deutsch",
            Language::Spanish => "Espa\u{f1}ol",
            Language::Swedish => "Svenska",
            Language::Dutch => "Nederlands",
            Language::Polish => "Polski",
        }
    }

    /// The one after (or before) it in `among`, round and round.
    fn step(self, among: &[Language], back: bool) -> Self {
        let n = among.len();
        match among.iter().position(|&l| l == self) {
            Some(i) => among[(i + if back { n - 1 } else { 1 }) % n],
            None => among.first().copied().unwrap_or(self),
        }
    }
}

/// `--language=`'s value.
pub fn from_flag(code: &str) -> Result<Language, String> {
    Language::from_code(code).ok_or_else(|| {
        let codes = Language::ALL.map(Language::code).join(", ");
        format!("--language={code}: not one of {codes}")
    })
}

/// The language in use, and the one the settings keep: `--language` changes the first alone.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct PlayerLanguage {
    pub now: Language,
    pub kept: Language,
    /// Those with texts here (`available`): what the setting offers.
    pub choices: Vec<Language>,
}

impl PlayerLanguage {
    /// The setting one step on, or back.
    pub fn cycle(&mut self, back: bool) {
        self.now = self.now.step(&self.choices, back);
        self.kept = self.now;
    }
}

/// The original's texts in `language`, else in English; None without the original's files.
pub fn original_texts(levels: &LevelList, language: Language) -> Option<Texts> {
    let install = levels.data_dir.parent().filter(|_| levels.original_files)?;
    let dir = pop3_format::install::subdir(install, "language");
    let read = |l: Language| {
        Texts::load(&dir, l.number())
            .map_err(|e| warn!("{} texts: {e}", l.name()))
            .ok()
            .filter(|t| !t.texts.is_empty())
    };
    read(language).or_else(|| {
        (language != Language::English)
            .then(|| read(Language::English))
            .flatten()
    })
}

/// The languages with texts: our interface's, those of the install's language files, those one of our levels is written in.
fn available(levels: &LevelList) -> Vec<Language> {
    let original = levels
        .data_dir
        .parent()
        .filter(|_| levels.original_files)
        .map(|i| pop3_format::install::subdir(i, "language"));
    let has = |l: &Language| {
        let file = format!("lang{:02}.dat", l.number());
        let in_original = || {
            let path = pop3_format::find_file(original.as_deref()?, &file)?;
            // A language not in this release is a file of 3 bytes.
            Some(std::fs::metadata(path).ok()?.len() > 3)
        };
        crate::texts::written_in(*l)
            || in_original() == Some(true)
            || levels.custom_files().any(|f| {
                let ours = format!("lang/{}.ftl", l.code());
                f.parent().is_some_and(|d| d.join(ours).is_file())
            })
    };
    Language::ALL.into_iter().filter(has).collect()
}

/// The language was changed since the launch: what was read at `Startup` is to be read again.
pub fn switched(language: Res<PlayerLanguage>) -> bool {
    language.is_changed() && !language.is_added()
}

pub struct LanguagePlugin {
    /// `--language`: this run's, over the setting.
    pub flag: Option<Language>,
}

impl Plugin for LanguagePlugin {
    /// After the settings and the level list.
    fn build(&self, app: &mut App) {
        let flag = self.flag;
        let world = app.world_mut();
        let choices = available(world.resource::<LevelList>());
        let mut language = world.resource_mut::<PlayerLanguage>();
        language.choices = choices;
        language.now = flag.unwrap_or(language.kept);
        let now = language.now;
        crate::texts::set_language(now);
        world.resource_mut::<LevelList>().read_texts(now.code());
        app.add_systems(
            PreUpdate,
            (use_language, crate::texts::write_again)
                .chain()
                .run_if(switched),
        )
        .add_systems(Update, read_our_levels.run_if(switched));
    }
}

fn use_language(language: Res<PlayerLanguage>) {
    crate::texts::set_language(language.now);
}

fn read_our_levels(
    language: Res<PlayerLanguage>,
    mut levels: ResMut<LevelList>,
    mut book: ResMut<crate::messages::MessageBook>,
) {
    // Not a change of level.
    let levels = levels.bypass_change_detection();
    levels.read_texts(language.now.code());
    book.read_level_again();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_and_numbers_are_the_language_files() {
        for l in Language::ALL {
            assert_eq!(Language::from_code(l.code()), Some(l));
            assert!(
                pop3_format::language::LANGUAGES
                    .iter()
                    .any(|&(n, name)| n == l.number() && name == format!("{l:?}")),
                "{l:?}"
            );
        }
        assert_eq!(Language::from_code("FR "), Some(Language::French));
        assert_eq!(from_flag("de"), Ok(Language::German));
        assert!(from_flag("xx").unwrap_err().contains("en, fr, de"));
    }

    #[test]
    fn the_setting_goes_round_the_languages_there_are() {
        use Language::{English, French, Polish};
        let mut l = PlayerLanguage {
            choices: vec![English, French, Polish],
            ..default()
        };
        l.cycle(false);
        assert_eq!((l.now, l.kept), (French, French));
        l.cycle(true);
        l.cycle(true);
        assert_eq!(l.now, Polish);
        // A setting made with an install, played without: on to one there is.
        l.now = Language::German;
        l.cycle(false);
        assert_eq!(l.now, English);
    }

    #[test]
    fn an_original_language_file_without_texts_is_not_offered_and_reads_as_english() {
        let root = std::env::temp_dir().join(format!("pop3-language-{}", std::process::id()));
        let dir = root.join("language");
        std::fs::create_dir_all(&dir).unwrap();
        let text = |s: &str| {
            s.bytes()
                .chain([0])
                .flat_map(|b| [b, 0])
                .collect::<Vec<u8>>()
        };
        std::fs::write(dir.join("lang00.dat"), text("made up")).unwrap();
        std::fs::write(dir.join("lang04.dat"), text("invent\u{e9}")).unwrap();
        std::fs::write(dir.join("lang02.dat"), [0x20, 0x0D, 0x0A]).unwrap();
        let levels = LevelList {
            data_dir: root.join("data"),
            original_files: true,
            ..default()
        };
        let ours = [Language::English, Language::French, Language::German];
        let spanish = [&ours[..], &[Language::Spanish]].concat();
        assert_eq!(available(&levels), spanish);
        let first = |l| original_texts(&levels, l).unwrap().texts[0].clone();
        assert!(first(Language::Spanish).starts_with("invent"));
        assert_eq!(first(Language::German), "made up");
        assert_eq!(first(Language::Polish), "made up", "no file at all");
        let none = LevelList {
            original_files: false,
            ..levels
        };
        assert_eq!(available(&none), ours);
        assert_eq!(original_texts(&none, Language::French), None);
        std::fs::remove_dir_all(&root).unwrap();
    }
}
