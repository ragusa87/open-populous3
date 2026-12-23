//! The level's messages (rev/ui.md "Messages: icons and the message dialog"): icons in a column right of
//! the panel, each with an optional text that opens as a modal dialog. While a dialog is open the game turn does not
//! run (`Messages::holds_turn`): the driver runs no tick and applies only the message commands until it closes.

use crate::id::Id;
use crate::time::{Countdown, Tick, Ticks};

/// At most this many messages at once; a new one past it removes the oldest.
pub const MAX_MESSAGES: usize = 32;

pub type MessageId = Id<Message>;

/// What a message is about: its icon, tooltip (texts 954-960), timeout, cap and dialog buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum MessageKind {
    Narrative,
    Objective,
    Information,
    SpellCastAlert,
    BattleAlert,
    WorshipAlert,
    ReturnZoom,
    /// A preacher made one of the player's people listen: a battle alert with its own picture.
    PreachAlert,
    /// A firewarrior's shot hit: the third battle alert.
    FireboltAlert,
}

impl MessageKind {
    pub const ALL: [MessageKind; 9] = [
        Self::Narrative,
        Self::Objective,
        Self::Information,
        Self::SpellCastAlert,
        Self::BattleAlert,
        Self::WorshipAlert,
        Self::ReturnZoom,
        Self::PreachAlert,
        Self::FireboltAlert,
    ];

    /// The battle family: battle, preaching and firebolt alerts.
    pub fn is_battle(self) -> bool {
        matches!(
            self,
            Self::BattleAlert | Self::PreachAlert | Self::FireboltAlert
        )
    }

    /// How long it stays by default; None: until deleted.
    pub fn timeout(self) -> Option<Ticks> {
        match self {
            Self::Narrative | Self::Objective | Self::Information => None,
            Self::SpellCastAlert | Self::BattleAlert | Self::PreachAlert | Self::WorshipAlert => {
                Some(Ticks::new(500))
            }
            Self::FireboltAlert => Some(Ticks::new(250)),
            Self::ReturnZoom => Some(Ticks::new(100)),
        }
    }

    /// How many of this kind at once; a new one past it removes the oldest of the kind.
    pub fn cap(self) -> Option<usize> {
        match self {
            Self::Narrative | Self::Objective => Some(1),
            Self::BattleAlert | Self::PreachAlert | Self::FireboltAlert | Self::WorshipAlert => {
                Some(8)
            }
            _ => None,
        }
    }

    /// Its icon's bounce, the part of the impact speed kept, out of 256.
    pub fn bounce(self) -> u32 {
        match self {
            Self::SpellCastAlert | Self::BattleAlert | Self::PreachAlert | Self::FireboltAlert => {
                64
            }
            Self::ReturnZoom => 32,
            _ => 100,
        }
    }

    /// The tooltip of its icon, a language text number.
    pub fn tooltip_text(self) -> usize {
        match self {
            Self::PreachAlert | Self::FireboltAlert => Self::BattleAlert.tooltip_text(),
            _ => 954 + self as usize,
        }
    }
}

/// What a message says: a level script's message number (ai-scripts.md `CREATE_MSG_*`), or one of the engine's own
/// tips, by its language text number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum MessageText {
    Script(u16),
    Tip(u16),
}

/// The tip for mana wasted while a spell is paused (rev/economy.md "Mana distribution and cast cost").
pub const TIP_MANA_WASTED: u16 = 1187;
/// The tip for spells charging too slowly (rev/economy.md "The mana bar (HUD)").
pub const TIP_SLOW_CHARGE: u16 = 605;

/// Where a message looks (right click, `CREATE_MSG_INFORMATION_ZOOM`): a world point and a camera angle (0-2047).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MessageZoom {
    pub at: (u16, u16),
    pub angle: u16,
}

/// What an alert is about (alerts.rs): the other tribe, and its spell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct About {
    pub tribe: crate::tribes::TribeId,
    pub spell: Option<crate::spell_book::SpellKind>,
}

/// The dialog's buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Buttons {
    Ok,
    OkDelete,
    OkSaveExit,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Message {
    pub id: MessageId,
    pub kind: MessageKind,
    pub text: Option<MessageText>,
    pub zoom: Option<MessageZoom>,
    pub created: Tick,
    /// Removed when it runs out.
    pub expiry: Option<Countdown>,
    /// OK also removes it, and the dialog has no Delete (`SET_MSG_DELETE_ON_OK`).
    pub delete_on_ok: bool,
    /// Its dialog opens by itself (`SET_MSG_AUTO_OPEN_DLG`), once.
    pub auto_open: bool,
    /// Its dialog was opened at least once.
    pub seen: bool,
    /// OK, Save, Exit (`SET_MSG_OK_SAVE_EXIT_DLG`).
    pub ok_save_exit: bool,
    /// OK takes the camera back where it was when the message came (`SET_MSG_RETURN_ON_OK`).
    pub return_on_ok: bool,
    /// A right click (zoom) also opens its dialog (`SET_MSG_OPEN_DLG_ON_RMB_ZOOM`).
    pub rmb_opens: bool,
    /// A left click (open) also zooms (`SET_MSG_ZOOM_ON_LMB_OPEN_DLG`).
    pub lmb_zooms: bool,
    /// An alert's (alerts.rs).
    #[serde(default)]
    pub about: Option<About>,
}

impl Message {
    pub fn buttons(&self) -> Buttons {
        if self.ok_save_exit {
            Buttons::OkSaveExit
        } else if self.delete_on_ok || self.kind == MessageKind::Narrative {
            Buttons::Ok
        } else {
            Buttons::OkDelete
        }
    }
}

/// The open dialog: a message's, or a plain one with no icon (`OPEN_DIALOG`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Dialog {
    Message(MessageId),
    Plain(MessageText),
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Messages {
    /// Oldest first: the bottom of the column.
    list: Vec<Message>,
    open: Option<Dialog>,
    next: u32,
    /// `AUTO_MESSAGES OFF`: the script's message commands (and its input lock ones) do nothing.
    pub script_off: bool,
    /// The tips already given this game (`tip`).
    #[serde(default)]
    tips: Vec<u16>,
    /// Where a battle alert was removed, and until when none of the same kind comes near there (alerts.rs).
    #[serde(default)]
    deleted: Vec<((u16, u16), Tick)>,
}

impl Messages {
    pub fn list(&self) -> &[Message] {
        &self.list
    }

    pub fn get(&self, id: MessageId) -> Option<&Message> {
        self.list.iter().find(|m| m.id == id)
    }

    pub fn dialog(&self) -> Option<Dialog> {
        self.open
    }

    /// A dialog is open: no game turn runs.
    pub fn holds_turn(&self) -> bool {
        self.open.is_some()
    }

    /// A new message, last of the list; the oldest of its kind goes past the kind's cap, the oldest of all past
    /// `MAX_MESSAGES`.
    pub fn add(&mut self, kind: MessageKind, text: Option<MessageText>, now: Tick) -> MessageId {
        if let Some(cap) = kind.cap()
            && self.list.iter().filter(|m| m.kind == kind).count() >= cap
            && let Some(i) = self.list.iter().position(|m| m.kind == kind)
        {
            self.forget(i, crate::alerts::DELETED_FOR, now);
        }
        if self.list.len() >= MAX_MESSAGES {
            self.forget(0, crate::alerts::DELETED_FOR, now);
        }
        self.next += 1;
        let id = Id::from_raw(self.next);
        let expiry = kind.timeout().map(Countdown::new);
        self.list.push(Message {
            id,
            kind,
            text,
            zoom: None,
            created: now,
            expiry,
            delete_on_ok: false,
            auto_open: false,
            seen: false,
            ok_save_exit: false,
            return_on_ok: false,
            rmb_opens: false,
            lmb_zooms: false,
            about: None,
        });
        id
    }

    /// One of the engine's tips, an information message given once a game (rev/ui.md "Notifications").
    pub fn tip(&mut self, text: u16, now: Tick) {
        if !self.tips.contains(&text) {
            self.tips.push(text);
            self.add(MessageKind::Information, Some(MessageText::Tip(text)), now);
        }
    }

    /// The message added last, for the `SET_MSG_*` options.
    pub fn last_mut(&mut self) -> Option<&mut Message> {
        self.list.last_mut()
    }

    /// `CREATE_MSG_INFORMATION_ZOOM`: an information message looking at `zoom`, gone after 3000 turns, OK deletes
    /// it and takes the camera back, a right click opens it, a left click zooms.
    pub fn add_zoom(&mut self, text: MessageText, zoom: MessageZoom, now: Tick) -> MessageId {
        let id = self.add(MessageKind::Information, Some(text), now);
        let m = self.last_mut().expect("just added");
        m.zoom = Some(zoom);
        m.expiry = Some(Countdown::new(Ticks::new(3000)));
        (m.delete_on_ok, m.return_on_ok, m.rmb_opens, m.lmb_zooms) = (true, true, true, true);
        id
    }

    /// `SET_MSG_TIMEOUT`: removed after `turns` (0: never).
    pub fn set_timeout(&mut self, turns: u32) {
        if let Some(m) = self.last_mut() {
            m.expiry = (turns > 0).then(|| Countdown::new(Ticks::new(turns)));
        }
    }

    /// `SET_MSG_AUTO_OPEN_DLG`: its dialog opens now, or once the open one closes.
    pub fn set_auto_open(&mut self) {
        if let Some(m) = self.last_mut() {
            m.auto_open = true;
        }
        self.open_next_auto();
    }

    /// Opens message `id`'s dialog, if it has a text and no dialog is open.
    pub fn open(&mut self, id: MessageId) -> bool {
        if self.open.is_some() {
            return false;
        }
        let Some(m) = self
            .list
            .iter_mut()
            .find(|m| m.id == id && m.text.is_some())
        else {
            return false;
        };
        m.seen = true;
        self.open = Some(Dialog::Message(id));
        true
    }

    /// `OPEN_DIALOG`: a plain OK dialog with no icon, if none is open.
    pub fn open_plain(&mut self, text: MessageText) {
        if self.open.is_none() {
            self.open = Some(Dialog::Plain(text));
        }
    }

    /// OK (`delete`: Delete) on the open dialog at turn `now`: it closes, its message goes if deleted or
    /// `delete_on_ok`; the next unseen auto-open message opens.
    pub fn close(&mut self, delete: bool, now: Tick) {
        if let Some(Dialog::Message(id)) = self.open.take()
            && let Some(i) = self.list.iter().position(|m| m.id == id)
            && (delete || self.list[i].delete_on_ok)
        {
            self.forget(i, crate::alerts::DELETED_FOR, now);
        }
        self.open_next_auto();
    }

    /// The message goes (its dialog too if open): by hand, Shift + right click; else the client's alert of a fight
    /// in sight, which the original never makes (nothing remembered).
    pub fn delete(&mut self, id: MessageId, by_hand: bool, now: Tick) {
        if let Some(i) = self.list.iter().position(|m| m.id == id) {
            if by_hand {
                self.forget(i, crate::alerts::DELETED_BY_HAND_FOR, now);
            } else {
                self.remove_at(i);
            }
        }
    }

    /// Message `i` goes; a battle alert's place is kept quiet `for_` turns, the entry with the least time left
    /// making room when the list is full.
    fn forget(&mut self, i: usize, for_: Ticks, now: Tick) {
        let m = &self.list[i];
        if m.kind.is_battle()
            && let Some(zoom) = m.zoom
        {
            let until = now.plus(for_);
            if self.deleted.len() >= crate::alerts::DELETED_KEPT
                && let Some(k) =
                    (0..self.deleted.len()).min_by_key(|&k| self.deleted[k].1.since(now))
            {
                self.deleted.remove(k);
            }
            self.deleted.push((zoom.at, until));
        }
        self.remove_at(i);
    }

    /// Whether an alert of `kind` near `at` is still up, or one was removed near there lately.
    pub fn alerted_near(&self, kind: MessageKind, at: (u16, u16), now: Tick) -> bool {
        use crate::alerts::near;
        self.list
            .iter()
            .any(|m| m.kind == kind && m.zoom.is_some_and(|z| near(z.at, at)))
            || self
                .deleted
                .iter()
                .any(|&(spot, until)| near(spot, at) && until.since(now) > 0)
    }

    /// `CLEAR_ALL_MSG`: every message goes, a plain dialog stays.
    pub fn clear(&mut self) {
        self.list.clear();
        if matches!(self.open, Some(Dialog::Message(_))) {
            self.open = None;
        }
    }

    /// One game turn: the timeouts run down, the expired go.
    pub fn tick(&mut self) {
        let open = self.open;
        let mut expired = Vec::new();
        for m in &mut self.list {
            if let Some(c) = &mut m.expiry
                && c.tick()
                && open != Some(Dialog::Message(m.id))
            {
                expired.push(m.id);
            }
        }
        self.list.retain(|m| !expired.contains(&m.id));
    }

    fn remove_at(&mut self, i: usize) {
        let gone = self.list.remove(i);
        if self.open == Some(Dialog::Message(gone.id)) {
            self.open = None;
        }
    }

    fn open_next_auto(&mut self) {
        if let Some(id) = self
            .list
            .iter()
            .find(|m| m.auto_open && !m.seen && m.text.is_some())
            .map(|m| m.id)
        {
            self.open(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: Option<MessageText> = Some(MessageText::Script(17));

    #[test]
    fn a_narrative_or_objective_replaces_the_one_before() {
        let mut m = Messages::default();
        let first = m.add(MessageKind::Narrative, T, Tick::ZERO);
        m.add(MessageKind::Information, T, Tick::ZERO);
        let second = m.add(MessageKind::Narrative, T, Tick::ZERO);
        assert!(m.get(first).is_none());
        assert_eq!(
            m.list().iter().map(|x| x.kind).collect::<Vec<_>>(),
            [MessageKind::Information, MessageKind::Narrative]
        );
        assert_eq!(m.list()[1].id, second);
    }

    #[test]
    fn past_32_the_oldest_goes() {
        let mut m = Messages::default();
        let first = m.add(MessageKind::Information, T, Tick::ZERO);
        for _ in 0..MAX_MESSAGES {
            m.add(MessageKind::Information, T, Tick::ZERO);
        }
        assert_eq!(m.list().len(), MAX_MESSAGES);
        assert!(m.get(first).is_none());
    }

    #[test]
    fn alerts_time_out_story_messages_stay() {
        let mut m = Messages::default();
        m.add(MessageKind::BattleAlert, None, Tick::ZERO);
        m.add(MessageKind::Information, T, Tick::ZERO);
        for _ in 0..499 {
            m.tick();
        }
        assert_eq!(m.list().len(), 2);
        m.tick();
        assert_eq!(
            m.list().iter().map(|x| x.kind).collect::<Vec<_>>(),
            [MessageKind::Information]
        );
    }

    #[test]
    fn a_script_timeout_overrides_and_zero_keeps_it() {
        let mut m = Messages::default();
        m.add(MessageKind::Information, T, Tick::ZERO);
        m.set_timeout(2);
        m.add(MessageKind::SpellCastAlert, T, Tick::ZERO);
        m.set_timeout(0);
        m.tick();
        m.tick();
        assert_eq!(
            m.list().iter().map(|x| x.kind).collect::<Vec<_>>(),
            [MessageKind::SpellCastAlert]
        );
    }

    #[test]
    fn auto_open_holds_the_turn_until_ok() {
        let mut m = Messages::default();
        let id = m.add(MessageKind::Information, T, Tick::ZERO);
        m.set_auto_open();
        assert_eq!(m.dialog(), Some(Dialog::Message(id)));
        assert!(m.holds_turn());
        m.close(false, Tick::ZERO);
        assert!(!m.holds_turn());
        assert!(m.get(id).is_some(), "OK keeps it");
    }

    #[test]
    fn delete_on_ok_removes_on_ok_and_drops_the_delete_button() {
        let mut m = Messages::default();
        let id = m.add(MessageKind::Information, T, Tick::ZERO);
        assert_eq!(m.get(id).unwrap().buttons(), Buttons::OkDelete);
        m.last_mut().unwrap().delete_on_ok = true;
        assert_eq!(m.get(id).unwrap().buttons(), Buttons::Ok);
        assert!(m.open(id));
        m.close(false, Tick::ZERO);
        assert!(m.get(id).is_none());
    }

    #[test]
    fn a_second_auto_open_waits_for_the_first_to_close() {
        let mut m = Messages::default();
        let a = m.add(MessageKind::Information, T, Tick::ZERO);
        m.set_auto_open();
        let b = m.add(MessageKind::Information, T, Tick::ZERO);
        m.set_auto_open();
        assert_eq!(m.dialog(), Some(Dialog::Message(a)));
        m.close(true, Tick::ZERO);
        assert_eq!(m.dialog(), Some(Dialog::Message(b)));
        m.close(false, Tick::ZERO);
        assert_eq!(m.dialog(), None, "seen once, not again");
    }

    #[test]
    fn a_message_without_text_never_opens() {
        let mut m = Messages::default();
        let id = m.add(MessageKind::BattleAlert, None, Tick::ZERO);
        assert!(!m.open(id));
    }

    #[test]
    fn the_open_message_does_not_expire_under_the_dialog() {
        let mut m = Messages::default();
        let id = m.add(MessageKind::SpellCastAlert, T, Tick::ZERO);
        m.set_timeout(1);
        m.open(id);
        m.tick();
        assert!(m.get(id).is_some());
    }

    #[test]
    fn clear_empties_the_list_and_closes_a_message_dialog_not_a_plain_one() {
        let mut m = Messages::default();
        let id = m.add(MessageKind::Information, T, Tick::ZERO);
        m.open(id);
        m.clear();
        assert!(m.list().is_empty() && m.dialog().is_none());
        m.open_plain(MessageText::Script(3));
        m.clear();
        assert_eq!(m.dialog(), Some(Dialog::Plain(MessageText::Script(3))));
    }

    #[test]
    fn a_zoom_message_carries_its_flags() {
        let mut m = Messages::default();
        let zoom = MessageZoom {
            at: (768, 1280),
            angle: 52,
        };
        let id = m.add_zoom(MessageText::Script(38), zoom, Tick::ZERO);
        let msg = m.get(id).unwrap();
        assert_eq!(
            (msg.kind, msg.zoom, msg.buttons()),
            (MessageKind::Information, Some(zoom), Buttons::Ok)
        );
        assert_eq!(msg.expiry.map(|c| c.total().get()), Some(3000));
        assert!(msg.return_on_ok && msg.rmb_opens && msg.lmb_zooms);
    }

    #[test]
    fn deleting_the_open_message_closes_its_dialog() {
        let mut m = Messages::default();
        let id = m.add(MessageKind::Objective, T, Tick::ZERO);
        m.open(id);
        m.delete(id, true, Tick::ZERO);
        assert!(!m.holds_turn());
    }
}
