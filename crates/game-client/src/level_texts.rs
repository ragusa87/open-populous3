//! A level of ours' own texts (docs/specs/level-format.md "Making a level"): `lang/<language>.ftl` in its folder,
//! Fluent files with the keys `name`, `objective`, `briefing`, `ending` and `message-<n>` for message `n` of its scripts. A key the player's
//! language lacks is read in English.

use bevy::log::warn;
use fluent_bundle::{FluentBundle, FluentResource};
use fluent_syntax::ast::Entry;
use std::collections::BTreeMap;
use std::path::Path;

pub const NAME: &str = "name";
/// What to do to win, in a line: kept at hand during the level (`messages::goal`).
pub const OBJECTIVE: &str = "objective";
pub const BRIEFING: &str = "briefing";
/// Told once the level is won, however it was.
pub const ENDING: &str = "ending";
/// The language every level is written in first.
pub const ENGLISH: &str = "en";

/// The key of message `n` of the level's scripts.
pub fn message_key(n: u32) -> String {
    format!("message-{n}")
}

/// The texts by key, each in the best language that has it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LevelTexts(BTreeMap<String, String>);

impl LevelTexts {
    /// The texts of the level in `folder`, in `language` else English; empty without any.
    pub fn load(folder: &Path, language: &str) -> Self {
        let read = |lang: &str| {
            let path = folder.join("lang").join(format!("{lang}.ftl"));
            let text = std::fs::read_to_string(&path).ok()?;
            let (texts, errors) = parse(&text);
            for e in errors {
                warn!("{}: {e}", path.display());
            }
            Some(texts)
        };
        let mut texts = read(ENGLISH).unwrap_or_default();
        if language != ENGLISH {
            texts.extend(read(language).unwrap_or_default());
        }
        LevelTexts(texts)
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.0.get(key).map(String::as_str)
    }
}

/// A Fluent file's messages by key (none takes a variable), and what is wrong in it: the entries that do not read are
/// left out.
pub fn parse(source: &str) -> (BTreeMap<String, String>, Vec<String>) {
    let mut wrong = Vec::new();
    let resource =
        FluentResource::try_new(source.to_string()).unwrap_or_else(|(partial, errors)| {
            wrong.extend(errors.iter().map(ToString::to_string));
            partial
        });
    let keys: Vec<String> = resource
        .entries()
        .filter_map(|e| match e {
            Entry::Message(m) => Some(m.id.name.to_string()),
            _ => None,
        })
        .collect();
    let mut bundle = FluentBundle::new(vec![unic_langid::LanguageIdentifier::default()]);
    bundle.set_use_isolating(false);
    if let Err(errors) = bundle.add_resource(resource) {
        wrong.extend(errors.iter().map(ToString::to_string));
    }
    let mut texts = BTreeMap::new();
    for key in keys {
        let Some(pattern) = bundle.get_message(&key).and_then(|m| m.value()) else {
            continue;
        };
        let mut errors = Vec::new();
        let text = bundle.format_pattern(pattern, None, &mut errors);
        wrong.extend(errors.iter().map(|e| format!("{key}: {e}")));
        texts.insert(key, text.into_owned());
    }
    (texts, wrong)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_s_messages_by_key_several_lines_included() {
        let (texts, wrong) = parse(
            "# a comment\nname = Two shores\nbriefing =\n    Cross the water.\n\n    Then { name } is yours.\nmessage-3 = Look there\n",
        );
        assert_eq!(wrong, Vec::<String>::new());
        assert_eq!(texts[NAME], "Two shores");
        assert_eq!(
            texts[BRIEFING],
            "Cross the water.\n\nThen Two shores is yours."
        );
        assert_eq!(texts[&message_key(3)], "Look there");
        assert_eq!(texts.len(), 3);
    }

    #[test]
    fn a_broken_entry_is_told_and_left_out() {
        let (texts, wrong) = parse("name = Bay\nnot a message\nbriefing = Read { nothing }\n");
        assert_eq!(texts.get(NAME).map(String::as_str), Some("Bay"));
        assert_eq!(wrong.len(), 2, "{wrong:?}");
    }

    #[test]
    fn the_player_s_language_then_english() {
        let dir = std::env::temp_dir().join(format!("pop3-texts-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("lang")).unwrap();
        std::fs::write(dir.join("lang/en.ftl"), "name = Bay\nbriefing = Go\n").unwrap();
        std::fs::write(dir.join("lang/fr.ftl"), "name = Baie\n").unwrap();
        let fr = LevelTexts::load(&dir, "fr");
        assert_eq!((fr.get(NAME), fr.get(BRIEFING)), (Some("Baie"), Some("Go")));
        assert_eq!(LevelTexts::load(&dir, "de").get(NAME), Some("Bay"));
        assert_eq!(LevelTexts::load(&dir, ENGLISH).get("message-1"), None);
        assert_eq!(
            LevelTexts::load(&dir.join("nowhere"), "fr"),
            LevelTexts::default()
        );
    }
}
