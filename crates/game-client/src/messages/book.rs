//! Where a message's words come from: with the original files, a script's message number goes through the original's
//! table (`pop3_format::language::script_message_text`) into the player's language file; without them, our own
//! words. On a level of ours, that level's own texts come first (`level_texts`). Callers only ask `get_message` and `tooltip`.

use crate::level_texts::{LevelTexts, OBJECTIVE, message_key};
use crate::texts::{t, t_with};
use bevy::prelude::*;
use game_core::message::{MessageKind, MessageText, TIP_MANA_WASTED, TIP_SLOW_CHARGE};
use pop3_format::language::{Language, script_message_text};

#[derive(Resource, Default)]
pub struct MessageBook {
    language: Option<Language>,
    level: LevelTexts,
    /// The index of the level `level` is for.
    follows: Option<usize>,
}

impl MessageBook {
    #[cfg(test)]
    pub fn new(language: Option<Language>) -> Self {
        MessageBook {
            language,
            ..default()
        }
    }

    /// Its level's texts changed: `follow_level` takes them again.
    pub fn read_level_again(&mut self) {
        self.follows = None;
    }

    /// What the level played asks for; only a level of ours says it.
    pub fn objective(&self) -> Option<&str> {
        self.level.get(OBJECTIVE)
    }

    pub fn get_message(&self, text: MessageText) -> String {
        match text {
            MessageText::Script(n) => match self.level.get(&message_key(n.into())) {
                Some(ours) => ours.to_string(),
                None if self.follows.is_some() => t_with("message-n", [("n", n.into())]),
                None => script_message_text(n)
                    .and_then(|t| self.language.as_ref()?.get(t))
                    .map_or_else(|| t_with("message-n", [("n", n.into())]), clean),
            },
            MessageText::Tip(n) => self.label(n as u32, our_tip(n)),
        }
    }

    /// A dialog button's label: the language file's text `text` (rev/ui.md "Planet view, dialog and panel details":
    /// 227 OK, 278 Save, 279 Exit, 323 Delete), else `ours`.
    pub fn label(&self, text: u32, ours: &str) -> String {
        self.language
            .as_ref()
            .and_then(|l| l.get(text as usize))
            .map_or_else(|| ours.to_string(), clean)
    }

    /// What its icon's tooltip says.
    pub fn tooltip(&self, kind: MessageKind) -> String {
        self.language
            .as_ref()
            .and_then(|l| l.get(kind.tooltip_text()))
            .map_or_else(|| ours(kind).to_string(), clean)
    }
}

fn ours(kind: MessageKind) -> &'static str {
    match kind {
        MessageKind::Narrative => t("message-story"),
        MessageKind::Objective => t("message-objective"),
        MessageKind::Information => t("message-information"),
        MessageKind::SpellCastAlert => t("alert-spell"),
        MessageKind::BattleAlert | MessageKind::PreachAlert | MessageKind::FireboltAlert => {
            t("alert-battle")
        }
        MessageKind::WorshipAlert => t("alert-worship"),
        MessageKind::ReturnZoom => t("message-return"),
    }
}

/// Our own words for an engine tip, for a game without the original's texts.
fn our_tip(text: u16) -> &'static str {
    match text {
        TIP_MANA_WASTED => t("tip-mana-lost"),
        TIP_SLOW_CHARGE => t("tip-slow-charge"),
        _ => "",
    }
}

fn clean(raw: &str) -> String {
    raw.replace("\r\n", "\n").trim().to_string()
}

pub(super) fn load(
    levels: Res<crate::world::LevelList>,
    language: Res<crate::language::PlayerLanguage>,
    mut book: ResMut<MessageBook>,
) {
    book.language = crate::language::original_texts(&levels, language.now);
}

/// The texts of the level played, when it is one of ours. Compared each frame: a loaded save changes the level
/// without a change of `LevelList` to see.
pub(super) fn follow_level(levels: Res<crate::world::LevelList>, mut book: ResMut<MessageBook>) {
    let custom = levels.custom_at(levels.index);
    let follows = custom.map(|_| levels.index);
    if book.follows != follows {
        book.follows = follows;
        book.level = custom.map(|c| c.texts.clone()).unwrap_or_default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn language() -> Language {
        let mut texts = vec![String::new(); 1400];
        texts[525] = "  first lesson\r\nsecond line ".into();
        texts[957] = "info tip".into();
        Language { texts }
    }

    #[test]
    fn a_script_message_reads_its_text_through_the_table() {
        let book = MessageBook::new(Some(language()));
        assert_eq!(
            book.get_message(MessageText::Script(17)),
            "first lesson\nsecond line"
        );
    }

    #[test]
    fn without_the_files_or_past_the_table_our_words() {
        assert_eq!(
            MessageBook::default().get_message(MessageText::Script(17)),
            "Message 17"
        );
        assert_eq!(
            MessageBook::new(Some(language())).get_message(MessageText::Script(400)),
            "Message 400"
        );
    }

    #[test]
    fn a_level_of_ours_has_its_own_messages_never_the_original_s() {
        let dir = std::env::temp_dir().join(format!("pop3-book-{}", std::process::id()));
        let level = dir.join("bay");
        std::fs::create_dir_all(level.join("lang")).unwrap();
        std::fs::write(level.join("levl2001.dat"), b"made up").unwrap();
        std::fs::write(
            level.join("lang/en.ftl"),
            "objective = Win\nmessage-2 = Ours\n",
        )
        .unwrap();
        let mut app = App::new();
        app.insert_resource(MessageBook::new(Some(language())))
            .insert_resource(crate::world::LevelList::generated_only().with_custom(
                &dir,
                None,
                Some("bay"),
            ))
            .add_systems(Update, follow_level);
        app.update();
        let says = |app: &App, n| {
            app.world()
                .resource::<MessageBook>()
                .get_message(MessageText::Script(n))
        };
        let goal = |app: &App| {
            let book = app.world().resource::<MessageBook>();
            book.objective().map(str::to_string)
        };
        assert_eq!(goal(&app).as_deref(), Some("Win"));
        assert_eq!(says(&app, 2), "Ours");
        assert_eq!(says(&app, 17), "Message 17");
        app.world_mut()
            .resource_mut::<crate::world::LevelList>()
            .index = 5;
        app.update();
        assert_eq!(goal(&app), None);
        assert_eq!(says(&app, 17), "first lesson\nsecond line");
    }

    #[test]
    fn tooltips_from_the_file_else_ours() {
        assert_eq!(
            MessageBook::new(Some(language())).tooltip(MessageKind::SpellCastAlert),
            "info tip"
        );
        assert_eq!(
            MessageBook::default().tooltip(MessageKind::Objective),
            "Objective"
        );
    }
}
