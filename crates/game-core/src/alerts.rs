//! The game's own alerts for the local player (rev/ui.md "Alerts, group numbers and tower coverage"): messages with
//! no text, a place to look at and the other tribe's colour. A fight, a sermon or a firewarrior's shot between the
//! player and another tribe, another tribe's spell, its people praying at a head.

use crate::map::GameMap;
use crate::message::{About, MessageKind, MessageZoom};
use crate::spell::Spell;
use crate::spell_book::SpellKind;
use crate::time::Ticks;
use crate::tribes::TribeId;
use crate::unit::torus_delta;

/// No second alert of a kind this near another, nor near one the player deleted (world units: 12 half-cells).
pub const NEAR: i32 = 12 * 256;
/// The deleted battle alerts whose places are remembered, and for how long: removed by hand (Shift + right click),
/// or any other way but a timeout (rev/ui.md "Alerts, group numbers and tower coverage" [exe]).
pub const DELETED_KEPT: usize = 16;
pub const DELETED_BY_HAND_FOR: Ticks = Ticks::new(800);
pub const DELETED_FOR: Ticks = Ticks::new(200);

/// The player the alerts are for.
const LOCAL: TribeId = TribeId::Blue;

/// How long another tribe's `spell` stays announced; None: not announced.
pub fn spell_timeout(spell: SpellKind) -> Option<Ticks> {
    Some(Ticks::new(match spell {
        SpellKind::Lightning | SpellKind::Hypnotism | SpellKind::Flatten => 120,
        SpellKind::AngelOfDeath => 240,
        SpellKind::Whirlwind
        | SpellKind::Swarm
        | SpellKind::Firestorm
        | SpellKind::Erosion
        | SpellKind::Swamp
        | SpellKind::LandBridge
        | SpellKind::Earthquake => 360,
        SpellKind::Volcano => 720,
        _ => return None,
    }))
}

/// Whether two world points are within `NEAR` on both axes.
pub fn near(a: (u16, u16), b: (u16, u16)) -> bool {
    torus_delta(a.0, b.0).abs() <= NEAR && torus_delta(a.1, b.1).abs() <= NEAR
}

/// The centre of the cell of a world point.
fn cell_centre((x, z): (u16, u16)) -> (u16, u16) {
    (x / 512 * 512 + 256, z / 512 * 512 + 256)
}

impl GameMap {
    fn alert(&mut self, kind: MessageKind, at: (u16, u16), about: About) {
        let now = self.now;
        self.messages.add(kind, None, now);
        let m = self.messages.last_mut().expect("just added");
        m.zoom = Some(MessageZoom {
            at: cell_centre(at),
            angle: 0,
        });
        m.about = Some(about);
    }

    /// `kind` (a battle's) happened at `at` between `one` and `other`: an alert when one of them is the player's,
    /// at most one of a kind a turn (rev/combat.md "Burning, flooding, attacks and moving ground" [exe]).
    pub(crate) fn alert_battle(
        &mut self,
        kind: MessageKind,
        at: (u16, u16),
        one: impl Into<crate::tribes::Owner>,
        other: impl Into<crate::tribes::Owner>,
    ) {
        let tribe = match (one.into().tribe(), other.into().tribe()) {
            (Some(LOCAL), Some(t)) | (Some(t), Some(LOCAL)) if t != LOCAL => t,
            _ => return,
        };
        let told_now = self
            .messages
            .list()
            .iter()
            .any(|m| m.kind == kind && m.about.is_some() && m.created == self.now);
        if self.tutorial || told_now || self.messages.alerted_near(kind, cell_centre(at), self.now)
        {
            return;
        }
        self.alert(kind, at, About { tribe, spell: None });
    }

    /// Another tribe casts `spell`.
    pub(crate) fn alert_spell(&mut self, tribe: TribeId, spell: &Spell) {
        let Some((kind, timeout)) = spell
            .kind()
            .and_then(|k| spell_timeout(k).map(|t| (k, t)))
            .filter(|_| tribe != LOCAL && !self.tutorial)
        else {
            return;
        };
        let Some(at) = self.spell_target(spell) else {
            return;
        };
        self.alert(
            MessageKind::SpellCastAlert,
            at,
            About {
                tribe,
                spell: Some(kind),
            },
        );
        self.messages.set_timeout(timeout.get());
    }

    /// Head `k`'s prayers: an alert when the last to come is another tribe's, once until nobody prays there or the
    /// last is the player's.
    pub(crate) fn alert_worship(&mut self, k: usize) {
        let last = self.totems[k]
            .queue
            .last()
            .and_then(|id| self.unit(*id))
            .and_then(|u| u.owner.tribe());
        let totem = &mut self.totems[k];
        let Some(tribe) = last.filter(|t| *t != LOCAL) else {
            totem.alerted = false;
            return;
        };
        if !std::mem::replace(&mut totem.alerted, true) && !self.tutorial {
            let at = (self.totems[k].x, self.totems[k].z);
            self.alert(MessageKind::WorshipAlert, at, About { tribe, spell: None });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(map: &GameMap) -> Vec<MessageKind> {
        map.messages.list().iter().map(|m| m.kind).collect()
    }

    #[test]
    fn a_battle_with_the_player_is_told_once_a_place() {
        let mut map = GameMap::sandbox_units();
        let kind = MessageKind::BattleAlert;
        map.alert_battle(kind, (5000, 5000), TribeId::Red, TribeId::Green);
        assert!(kinds(&map).is_empty(), "not the player's");
        map.alert_battle(kind, (5000, 5000), TribeId::Red, TribeId::Blue);
        map.alert_battle(kind, (5000 + 2560, 5000), TribeId::Blue, TribeId::Red);
        assert_eq!(kinds(&map), [kind], "the second is too near");
        assert_eq!(map.messages.list()[0].about.unwrap().tribe, TribeId::Red);
        map.alert_battle(kind, (5000 + 4096, 5000), TribeId::Blue, TribeId::Red);
        assert_eq!(kinds(&map), [kind], "one a turn");
        map.now = map.now.next();
        map.alert_battle(kind, (5000 + 4096, 5000), TribeId::Blue, TribeId::Red);
        map.alert_battle(
            MessageKind::PreachAlert,
            (5000, 5000),
            TribeId::Blue,
            TribeId::Red,
        );
        assert_eq!(map.messages.list().len(), 3, "further off, or another kind");
    }

    #[test]
    fn a_deleted_alerts_place_stays_quiet_a_while() {
        let kind = MessageKind::BattleAlert;
        let fight =
            |map: &mut GameMap| map.alert_battle(kind, (5000, 5000), TribeId::Red, TribeId::Blue);
        let wait = |map: &mut GameMap, turns: u32| {
            for _ in 0..turns {
                map.now = map.now.next();
            }
        };
        let mut map = GameMap::sandbox_units();
        fight(&mut map);
        let id = map.messages.list()[0].id;
        map.messages.delete(id, true, map.now);
        fight(&mut map);
        assert!(kinds(&map).is_empty());
        wait(&mut map, DELETED_FOR.get());
        fight(&mut map);
        assert!(kinds(&map).is_empty(), "by hand: 800 turns");
        wait(&mut map, DELETED_BY_HAND_FOR.get() - DELETED_FOR.get());
        fight(&mut map);
        assert_eq!(kinds(&map), [kind]);

        let mut map = GameMap::sandbox_units();
        fight(&mut map);
        for k in 1..=8u16 {
            wait(&mut map, 1);
            map.alert_battle(kind, (5000 + k * 4000, 5000), TribeId::Red, TribeId::Blue);
        }
        assert_eq!(kinds(&map).len(), 8, "the first one evicted");
        map.messages.clear();
        fight(&mut map);
        assert!(kinds(&map).is_empty(), "an eviction is remembered too");
        wait(&mut map, DELETED_FOR.get());
        fight(&mut map);
        assert_eq!(kinds(&map), [kind], "200 turns");

        let mut map = GameMap::sandbox_units();
        fight(&mut map);
        let id = map.messages.list()[0].id;
        map.messages.delete(id, false, map.now);
        fight(&mut map);
        assert_eq!(kinds(&map), [kind], "a fight in sight: nothing kept");
    }

    #[test]
    fn another_tribes_attack_spells_are_told() {
        let mut map = GameMap::sandbox_units();
        map.alert_spell(TribeId::Red, &Spell::Swarm { at: (900, 900) });
        map.alert_spell(TribeId::Blue, &Spell::Swarm { at: (900, 900) });
        map.alert_spell(TribeId::Red, &Spell::Blast { at: (900, 900) });
        assert_eq!(kinds(&map), [MessageKind::SpellCastAlert]);
        let m = &map.messages.list()[0];
        assert_eq!(m.about.unwrap().spell, Some(SpellKind::Swarm));
        assert_eq!(m.zoom.unwrap().at, (768, 768));
    }
}
