//! Where a message's words come from: with the original files, a script's message number goes through the original's
//! table (`pop3_format::language::script_message_text`) into the player's language file; without them, our own
//! words. Callers only ask `get_message` and `tooltip`.

use bevy::prelude::*;
use game_core::message::{MessageKind, MessageText, TIP_MANA_WASTED, TIP_SLOW_CHARGE};
use pop3_format::language::{Language, script_message_text};

#[derive(Resource, Default)]
pub struct MessageBook {
    language: Option<Language>,
}

impl MessageBook {
    pub fn new(language: Option<Language>) -> Self {
        MessageBook { language }
    }

    pub fn get_message(&self, text: MessageText) -> String {
        match text {
            MessageText::Script(n) => script_message_text(n)
                .and_then(|t| self.language.as_ref()?.get(t))
                .map_or_else(|| format!("Message {n}"), clean),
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
        MessageKind::Narrative => "Story",
        MessageKind::Objective => "Objective",
        MessageKind::Information => "Information",
        MessageKind::SpellCastAlert => {
            "Spell cast\nClick: look there. Shift + right click: delete."
        }
        MessageKind::BattleAlert | MessageKind::PreachAlert | MessageKind::FireboltAlert => {
            "Battle\nClick: look there. Shift + right click: delete."
        }
        MessageKind::WorshipAlert => "Worship\nClick: look there. Shift + right click: delete.",
        MessageKind::ReturnZoom => "Go back",
    }
}

/// Our own words for an engine tip, for a game without the original's texts.
fn our_tip(text: u16) -> &'static str {
    match text {
        TIP_MANA_WASTED => {
            "Mana is being lost: every spell still to charge is paused. Right-click a paused spell to resume it."
        }
        TIP_SLOW_CHARGE => {
            "Your spells charge slowly. More followers, busy ones above all, bring more mana."
        }
        _ => "",
    }
}

fn clean(raw: &str) -> String {
    raw.replace("\r\n", "\n").trim().to_string()
}

pub(super) fn load(levels: Res<crate::world::LevelList>, mut book: ResMut<MessageBook>) {
    if !levels.original_files {
        return;
    }
    let Some(install) = levels.data_dir.parent() else {
        return;
    };
    let dir = pop3_format::install::subdir(install, "language");
    *book = MessageBook::new(
        Language::load(&dir, 0)
            .map_err(|e| warn!("message texts: {e}"))
            .ok(),
    );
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
