//! Dev shortcut into the tutorial (`levl2079`, its script red's cpscr057): the game set up as it stands when the
//! Blast lesson begins, so the lesson can be played without the ones before it. Everything it sets is what the
//! level's own triggers and script would have set by then; the lesson itself then runs from the real script.
//!
//! Also the tutorial's own rules (rev/levels.md "Campaign progress and the tutorial flag", its 23 readers) that the
//! simulation keeps: `tutorial_rules` at load, `hold_tutorial_mana` every turn; the others where they apply (the
//! sermons' look and first check, the conversion roll, the stranded check, Blast's own blast, `GameMap::spawn`).

use crate::building::Reward;
use crate::map::GameMap;
use crate::spell::Spell;
use crate::spell_book::SpellKind;
use crate::terrain::DirtyRect;
use crate::tribes::TribeId;
use crate::vault::VaultPhase;

/// The tribe playing the tutorial: tribe 0, whose people get doubled life.
pub const PLAYER: TribeId = TribeId::Blue;
/// The tribe whose mana the tutorial holds at `MAX_MANA` every turn (red, its teacher).
pub const HELD_MANA: TribeId = TribeId::Red;

/// The script's variables at the start of the Blast lesson: the intro over (`$9` 9, `$49` 1, `$7` 0 out of the
/// planet view), the spell lessons' island reached (`$3` 0, its head used) and the spell chain at the Blast lesson
/// (`$30` 6).
const BLAST_LESSON_VARS: [(usize, i32); 5] = [(9, 9), (49, 1), (7, 0), (3, 0), (30, 6)];
/// One-shot Blasts the script gives when the lesson starts.
const BLAST_SHOTS: usize = 3;
/// The level's opening (the shaman's own start, the intro's flyby) is run this long at most before the skip.
const MAX_WAIT_TICKS: u32 = 3000;

impl GameMap {
    /// The tutorial's rules applied at load: the player's people at twice their life (its guard post, our camp fire, is
    /// refused in `GameMap::place_campfire`).
    pub(crate) fn tutorial_rules(&mut self) {
        for u in self
            .units
            .iter_mut()
            .filter(|u| u.owner == crate::tribes::Owner::Tribe(PLAYER))
        {
            u.health = u.health.doubled();
        }
    }

    /// Every turn in the tutorial, red's mana is held at `MAX_MANA`.
    pub(crate) fn hold_tutorial_mana(&mut self) {
        if let Some(t) = self.tribe_state.get_mut(HELD_MANA.as_usize()) {
            t.mana.bank = crate::mana::MAX_MANA;
        }
    }

    /// The tutorial at its Blast lesson: the totem pole that raises the land bridge has given its gifts (the bridge,
    /// the red braves to blast), the vault has taught Blast, the script's one-shots are given, its messages so far
    /// are gone, the shaman stands by the vault and the camera starts there. The level runs first until she takes
    /// orders. None when this map is not the tutorial (no such pole or vault), else the ground reshaped.
    pub fn skip_tutorial_to_blast(&mut self) -> Option<Vec<DirtyRect>> {
        let pole = self.totems.iter().position(|t| {
            t.gifts
                .iter()
                .any(|g| matches!(g, Reward::Cast(Spell::LandBridge { .. })))
        })?;
        let vault = self.buildings.iter().position(|b| {
            b.vault
                .is_some_and(|v| v.reward == Some(Reward::Spell(SpellKind::Blast)))
        })?;
        let script = self
            .tribe_scripts
            .iter()
            .position(|s| s.owner != TribeId::Blue)?;
        let mut dirty = Vec::new();
        for _ in 0..MAX_WAIT_TICKS {
            if self
                .shaman_of(TribeId::Blue)
                .is_none_or(crate::unit::Unit::takes_orders)
            {
                break;
            }
            dirty.extend(self.tick());
        }
        for &(var, value) in &BLAST_LESSON_VARS {
            self.tribe_scripts[script].set_var(var, value);
        }
        let totem = &mut self.totems[pole];
        (totem.dormant, totem.rising, totem.given) = (false, None, totem.occurrences.max(1));
        for gift in totem.gifts.clone() {
            dirty.extend(self.give(TribeId::Blue, gift));
        }
        dirty.extend(self.give(TribeId::Blue, Reward::Spell(SpellKind::Blast)));
        if let Some(v) = self.buildings[vault].vault.as_mut() {
            v.phase = VaultPhase::Spent;
        }
        for _ in 0..BLAST_SHOTS {
            crate::worship::one_more_shot(
                &mut self.tribe_state[TribeId::Blue.as_usize()].spells,
                SpellKind::Blast,
            );
        }
        self.messages.clear();
        (self.user_inputs_disabled, self.active_flyby) = (false, None);
        let door = self.buildings[vault].door();
        self.teleport_shaman(TribeId::Blue, door);
        let cell = |v: u16| (v as u32 / pop3_format::WORLD_UNITS_PER_CELL) as i32;
        self.start_camera = Some(crate::map::StartCamera {
            cell: Some((cell(door.0), cell(door.1))),
            angle: 0,
        });
        Some(dirty)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::building::{Building, BuildingKind};
    use crate::totem::{Totem, TotemKind};
    use crate::tribes::Owner;
    use crate::unit::UnitKind;

    #[test]
    fn the_tutorial_doubles_the_players_life_holds_reds_mana_and_has_no_guard_post() {
        let mut map = GameMap::sandbox_worship();
        let blue = map
            .units
            .iter()
            .position(|u| u.owner == Owner::Tribe(PLAYER))
            .unwrap();
        let before = map.units[blue].health.max();
        map.tutorial = true;
        map.tutorial_rules();
        assert_eq!(map.units[blue].health.max(), before * 2);
        let born = map.spawn(PLAYER, UnitKind::Brave, (5000, 5000)).health;
        assert!(born.max() > UnitKind::Brave.stats().life, "born doubled");
        let free = (0..128)
            .flat_map(|x| (0..128).map(move |z| (x, z)))
            .find(|&c| crate::campfire::can_place(&map, c))
            .expect("a free cell");
        assert_eq!(map.place_campfire(PLAYER, free), None, "no camp fire");
        assert!(map.place_campfire(HELD_MANA, free).is_some());
        map.tribe_state[1].mana.bank = crate::mana::Mana(0);
        map.tick();
        assert_eq!(map.tribe_state[1].mana.bank, crate::mana::MAX_MANA);
    }

    #[test]
    fn the_blast_lesson_starts_with_its_gifts_given_and_the_shaman_at_the_vault() {
        let mut map = GameMap::sandbox_worship();
        map.tribe_scripts = vec![crate::ai_script::TribeScript::empty(TribeId::Red)];
        let at = (40 * 512, 40 * 512);
        let red = (44 * 512, 40 * 512);
        let mut pole = Totem::new(TotemKind::Pole(0), at);
        pole.dormant = true;
        pole.gifts = vec![
            Reward::Cast(Spell::LandBridge {
                from: (40, 41),
                to: (40, 50),
            }),
            Reward::Person {
                kind: UnitKind::Brave,
                owner: Some(Owner::Tribe(TribeId::Red)),
                at: red,
            },
        ];
        map.totems.push(pole);
        let mut vault = Building::new(BuildingKind::Vault, Owner::Wild, 30 * 512, 30 * 512, 0);
        vault.vault = Some(crate::vault::Vault::new(
            Some(Reward::Spell(SpellKind::Blast)),
            10,
        ));
        let door = vault.door();
        map.add_building(vault);
        assert!(map.skip_tutorial_to_blast().is_some());
        assert!(
            map.units
                .iter()
                .any(|u| u.owner == TribeId::Red && (u.x, u.z) == red),
            "the red brave to blast"
        );
        assert!(
            map.tribe_state[0]
                .spells
                .slot(SpellKind::Blast)
                .is_some_and(|s| s.availability != crate::spell_book::Availability::Hidden)
        );
        assert_eq!(map.tribe_scripts[0].var(30), 6);
        let s = map.shaman_of(TribeId::Blue).unwrap();
        assert_eq!((s.x, s.z), door);
    }

    #[test]
    fn not_the_tutorial_nothing_changes() {
        let mut map = GameMap::sandbox_worship();
        let units = map.units.len();
        assert!(map.skip_tutorial_to_blast().is_none());
        assert_eq!(map.units.len(), units);
    }
}
