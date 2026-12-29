//! Which original levels are the campaign and which the tutorial, and the campaign's progress: the levels won and
//! reached (docs/specs/savegame.md "Campaign progress"), kept in our settings and in the original's
//! `save/SAVGAM00.HDR`, merged on launch.

use crate::texts::{t, t_with};
use crate::user_settings::SaveSettings;
use crate::world::LevelList;
use bevy::prelude::*;
use pop3_format::campaign::{Campaign, LevelFlags, SLOTS};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LevelKind {
    Tutorial(u8),
    /// Campaign level N (1-based), record slot N-1.
    Campaign(u8),
    /// One of ours (`assets/levels`), whatever its number: only `LevelList::kind` tells.
    Custom,
    Other,
}

/// `levlNNNN.dat`'s number, any case.
pub fn file_number(path: &Path) -> Option<u32> {
    let name = path.file_name()?.to_string_lossy().to_lowercase();
    name.strip_prefix("levl")?
        .strip_suffix(".dat")?
        .parse()
        .ok()
}

/// Campaign levels 1-25 and 28-30 (rev/menus.md "Front-end menus", the pause menu's campaign rule) are
/// `levl2001`..; level 79 is the only tutorial (rev/levels.md "The tutorial level").
pub fn kind(path: &Path) -> LevelKind {
    match file_number(path).and_then(|n| n.checked_sub(2000)) {
        Some(n @ (1..=25 | 28..=30)) => LevelKind::Campaign(n as u8),
        Some(79) => LevelKind::Tutorial(1),
        _ => LevelKind::Other,
    }
}

/// The tutorial's index in `files`, if the install has it.
pub fn tutorial(files: &[PathBuf]) -> Option<usize> {
    files
        .iter()
        .position(|f| matches!(kind(f), LevelKind::Tutorial(_)))
}

/// The tutorial was started once (main menu or the New game prompt): New game no longer asks about it (rev/levels.md
/// "The tutorial level": the original keeps the same bit in its options). Saved in the settings.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TutorialOffered(pub bool);

/// Campaign levels won and reached, one bit per level slot (bit N-1 = level N). A level can be played once either
/// is set, the original star map's rule.
#[derive(Resource, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progress {
    pub won: u32,
    pub reached: u32,
    /// The campaign's abilities, kept from the last level won (`game_core::campaign`); None: a new campaign's.
    #[serde(default)]
    pub abilities: Option<game_core::campaign::Abilities>,
    /// What else each level's record says (`LevelFlags::MARKS`): fought on, its bonus objectives met.
    #[serde(default)]
    pub marks: [u16; SLOTS],
}

impl Default for Progress {
    /// A new campaign: level 1 reached.
    fn default() -> Self {
        Progress {
            won: 0,
            reached: 1,
            abilities: None,
            marks: [0; SLOTS],
        }
    }
}

fn bit(level: u8) -> u32 {
    match level {
        1..=30 => 1 << (level - 1),
        _ => 0,
    }
}

impl Progress {
    pub fn available(&self, level: u8) -> bool {
        (self.won | self.reached) & bit(level) != 0
    }

    pub fn won(&self, level: u8) -> bool {
        self.won & bit(level) != 0
    }

    /// Level won and left (rev/levels.md "Campaign progress and the tutorial flag" [exe]): the level it leads to
    /// reached, by the campaign's branches (`leave_won`), then the always-on rule (`reach_joins`).
    pub fn win(&mut self, level: u8) {
        self.won |= bit(level);
        self.leave_won(level);
        self.reach_joins();
    }

    /// A campaign level lost or quit: the first level not won reached (same section).
    pub fn lose(&mut self) {
        if let Some(n) = self.first_not_won(1..=25) {
            self.reach(n);
        }
        self.reach_joins();
    }

    /// Campaign level `level` left with these record flags (`GameMap::record_flags`).
    pub fn mark(&mut self, level: u8, flags: u16) {
        if let Some(m) = (level as usize)
            .checked_sub(1)
            .and_then(|i| self.marks.get_mut(i))
        {
            *m |= flags & LevelFlags::MARKS;
        }
    }

    fn reach(&mut self, level: u8) {
        self.reached |= bit(level);
    }

    fn first_not_won(&self, mut levels: impl Iterator<Item = u8>) -> Option<u8> {
        levels.find(|&l| !self.won(l))
    }

    /// The branch rules leaving won level `level`: 1-15 lead on to the first level not won up to 16, and 16 opens
    /// all four of 16-19; 16-19 open each of them up to the first not won, then 20-21; 20 needs 16 and 17 won, 21
    /// needs 18 and 19 (else back to 16-19); 22-24 lead to the first not won up to 25; 25 to the credits. Past 25
    /// (levels the campaign table does not list): the next one [ours].
    fn leave_won(&mut self, level: u8) {
        match level {
            1..=15 => match self.first_not_won(level + 1..=16) {
                Some(n) if n < 16 => self.reach(n),
                _ => self.reach_16_to_19(),
            },
            16..=19 => self.leave_16_to_19(),
            20 | 21 => self.leave_20_21(),
            22..=24 => self.leave_22_to_24(level),
            25 => {}
            _ => self.reach(level.saturating_add(1)),
        }
    }

    fn reach_16_to_19(&mut self) {
        (16..=19).for_each(|l| self.reach(l));
    }

    fn leave_16_to_19(&mut self) {
        for l in 16..=19 {
            self.reach(l);
            if !self.won(l) {
                return;
            }
        }
        self.leave_20_21();
    }

    fn leave_20_21(&mut self) {
        match self.first_not_won([20, 21].into_iter()) {
            Some(20) if !(self.won(16) && self.won(17)) => self.reach_16_to_19(),
            Some(21) if !(self.won(18) && self.won(19)) => self.reach_16_to_19(),
            Some(n) => self.reach(n),
            None => self.leave_22_to_24(22),
        }
    }

    fn leave_22_to_24(&mut self, level: u8) {
        let n = self.first_not_won(level..=25).unwrap_or(25);
        self.reach(n);
    }

    /// Always on leaving a level: 16 and 17 won reach 20, 18 and 19 won reach 21.
    fn reach_joins(&mut self) {
        if self.won(16) && self.won(17) {
            self.reach(20);
        }
        if self.won(18) && self.won(19) {
            self.reach(21);
        }
    }

    /// Both together: a level open in either stays open. The original replaces its progress with a loaded save's
    /// instead [ours].
    pub fn merge(self, other: Progress) -> Progress {
        Progress {
            won: self.won | other.won,
            reached: self.reached | other.reached,
            abilities: self.abilities.or(other.abilities),
            marks: std::array::from_fn(|i| self.marks[i] | other.marks[i]),
        }
    }

    /// The level the level list opens on, among `levels` (campaign numbers in list order): the first available one
    /// not won yet, else the last available one.
    pub fn focus(&self, levels: &[u8]) -> Option<usize> {
        levels
            .iter()
            .position(|&l| self.available(l) && !self.won(l))
            .or_else(|| levels.iter().rposition(|&l| self.available(l)))
    }

    pub fn from_campaign(c: &Campaign) -> Progress {
        let mut p = Progress {
            won: 0,
            reached: 0,
            abilities: None,
            ..Progress::default()
        };
        for (slot, f) in c.flags.iter().enumerate() {
            let b = 1 << slot;
            if f.won() {
                p.won |= b;
            }
            if f.reached() {
                p.reached |= b;
            }
            p.marks[slot] = f.0 & LevelFlags::MARKS;
        }
        p
    }

    /// `c` with this progress's bits set; its other bits kept. `current` moves to the first level not won.
    pub fn onto(&self, c: &Campaign) -> Campaign {
        let mut out = c.clone();
        for (slot, flags) in out.flags.iter_mut().enumerate().take(SLOTS) {
            let b = 1 << slot;
            let mut f = flags.0 | self.marks[slot];
            if self.won & b != 0 {
                f |= LevelFlags::WON;
            }
            if self.reached & b != 0 {
                f |= LevelFlags::REACHED;
            }
            *flags = LevelFlags(f);
        }
        let levels: Vec<u8> = (1..=SLOTS as u8).collect();
        if let Some(i) = self.focus(&levels) {
            out.current = i as u8;
        }
        out
    }
}

/// The original's running campaign in the install holding `levels_dir`.
pub fn original_file(levels_dir: &Path) -> Option<PathBuf> {
    levels_dir.parent().map(pop3_format::campaign::slot0_path)
}

/// The original's progress, if its file is there and reads.
pub fn read_original(path: &Path) -> Option<Progress> {
    match Campaign::load(path) {
        Ok(c) => Some(Progress::from_campaign(&c)),
        Err(e) => {
            info!("campaign: {} not read ({e})", path.display());
            None
        }
    }
}

/// Into the original's existing file only (docs/specs/savegame.md: never created, only the flags and the current
/// level rewritten).
pub fn write_original(path: &Path, progress: &Progress) -> Result<(), String> {
    let c = Campaign::load(path).map_err(|e| e.to_string())?;
    progress
        .onto(&c)
        .write_into(path)
        .map_err(|e| e.to_string())
}

/// A level's line on the level page.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LevelEntry {
    /// The campaign level's number; None for a level of ours.
    pub number: Option<u8>,
    /// Its name in the player's language file or in its own texts, empty without one.
    pub name: String,
    /// In `LevelList::files`.
    pub index: usize,
    /// Whether it can be played.
    pub available: bool,
    pub won: bool,
    /// What the player reads about it before starting, empty without one (an original level's is not shown).
    pub briefing: String,
}

impl LevelEntry {
    /// "03 : name", else "Level 3" (rev/levels.md "Level header tribes, level 54 and level names"); a level of ours
    /// says so when `tagged`, and that it was won.
    pub fn title(&self, tagged: bool) -> String {
        match self.number {
            Some(n) if self.name.is_empty() => t_with("level", [("n", n.into())]),
            Some(n) => format!("{n:02} : {}", self.name),
            None => {
                let marks: Vec<&str> = [(tagged, t("level-custom")), (self.won, t("level-won"))]
                    .into_iter()
                    .filter_map(|(is, mark)| is.then_some(mark))
                    .collect();
                if marks.is_empty() {
                    self.name.clone()
                } else {
                    format!("{} ({})", self.name, marks.join(", "))
                }
            }
        }
    }
}

/// The language text naming level `number`: a campaign level, one of the three extra ones, or a multiplayer map (same
/// section).
pub fn name_text(number: u8) -> Option<u32> {
    const CAMPAIGN: [u32; 25] = [
        610, 640, 647, 653, 660, 663, 667, 671, 674, 678, 683, 685, 687, 689, 691, 693, 696, 698,
        700, 706, 708, 712, 714, 716, 718,
    ];
    const OTHERS: [(u8, u32); 19] = [
        (28, 1240),
        (29, 1241),
        (30, 1242),
        (80, 720),
        (82, 721),
        (83, 722),
        (84, 723),
        (94, 724),
        (100, 725),
        (109, 726),
        (110, 728),
        (111, 727),
        (112, 729),
        (120, 730),
        (127, 732),
        (128, 733),
        (131, 731),
        (133, 734),
        (134, 1243),
    ];
    let campaign = || CAMPAIGN.get((number as usize).checked_sub(1)?).copied();
    let other = || OTHERS.iter().find(|(n, _)| *n == number).map(|o| o.1);
    campaign().or_else(other)
}

/// What a game on the level at `levels.index` is called, to the player: an original level by `name`, what the player's
/// language file has for a text number, after its number in the campaign; anything else, or without a name there, as the
/// map says (`map_name`: its header's, a sandbox's, a generated island's).
pub fn game_name(levels: &LevelList, map_name: &str, name: impl Fn(u32) -> String) -> String {
    let file = levels
        .originals()
        .get(levels.index)
        .filter(|_| !map_name.starts_with(game_core::map::SANDBOX_PREFIX));
    let named = file.and_then(|f| {
        let number = u8::try_from(file_number(f)?.checked_sub(2000)?).ok()?;
        let name = Some(name(name_text(number)?)).filter(|n| !n.is_empty())?;
        Some(match kind(f) {
            LevelKind::Campaign(_) => format!("{number:02} : {name}"),
            _ => name,
        })
    });
    named.unwrap_or_else(|| map_name.to_string())
}

/// Whether the level of ours in `folder` is open: any but one of our campaign (`order`) past a level not won, itself
/// not won either.
pub fn custom_open(order: &[String], won: &CustomWon, folder: &str) -> bool {
    match order.iter().position(|f| f == folder) {
        Some(at) if at > 0 => won.0.contains(&order[at - 1]) || won.0.contains(folder),
        _ => true,
    }
}

/// The level page's levels: the campaign in its order, then ours: our campaign's in its order, then the others by name.
/// `name`: what the player's language file has for a text number.
pub fn level_entries(
    levels: &LevelList,
    progress: &Progress,
    won: &CustomWon,
    name: impl Fn(u32) -> String,
) -> Vec<LevelEntry> {
    let campaign = levels.originals().iter().enumerate();
    let campaign = campaign.filter_map(|(index, f)| match kind(f) {
        LevelKind::Campaign(number) => Some(LevelEntry {
            number: Some(number),
            name: name_text(number).map_or_else(String::new, &name),
            index,
            available: progress.available(number),
            won: progress.won(number),
            briefing: String::new(),
        }),
        _ => None,
    });
    let first = levels.originals().len();
    let mut ours: Vec<LevelEntry> = levels
        .custom
        .iter()
        .enumerate()
        .map(|(i, level)| LevelEntry {
            number: None,
            name: level.name.clone(),
            index: first + i,
            available: custom_open(&levels.order, won, &level.folder),
            won: won.0.contains(&level.folder),
            briefing: level
                .texts
                .get(crate::level_texts::BRIEFING)
                .unwrap_or_default()
                .to_string(),
        })
        .collect();
    let place = |e: &LevelEntry| {
        let folder = &levels.custom[e.index - first].folder;
        let at = levels.order.iter().position(|f| f == folder);
        at.unwrap_or(levels.order.len())
    };
    ours.sort_by_cached_key(|e| {
        let at = place(e);
        let name = (at == levels.order.len()).then(|| e.name.to_lowercase());
        (at, name, e.index)
    });
    campaign.chain(ours).collect()
}

/// The line the level page opens on: the campaign's next one (`Progress::focus`), else the first of ours not won yet,
/// else its first.
pub fn entry_focus(entries: &[&LevelEntry]) -> usize {
    let campaign = |e: &LevelEntry| e.number.is_some() && e.available;
    let next = |e: &LevelEntry| campaign(e) && !e.won;
    entries
        .iter()
        .position(|e| next(e))
        .or_else(|| entries.iter().rposition(|e| campaign(e)))
        .or_else(|| entries.iter().position(|e| !e.won))
        .unwrap_or(0)
}

/// Which levels the level page lists, kept in the settings.
#[derive(Resource, Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum LevelFilter {
    #[default]
    All,
    Original,
    Custom,
}

impl LevelFilter {
    const ORDER: [LevelFilter; 3] = [LevelFilter::All, LevelFilter::Original, LevelFilter::Custom];

    pub fn step(self, back: bool) -> Self {
        let at = Self::ORDER.iter().position(|&f| f == self).unwrap_or(0);
        Self::ORDER[(at + if back { 2 } else { 1 }) % 3]
    }

    pub fn label(self) -> &'static str {
        match self {
            LevelFilter::All => t("filter-all"),
            LevelFilter::Original => t("filter-original"),
            LevelFilter::Custom => t("filter-custom"),
        }
    }

    pub fn shows(self, level: &LevelEntry) -> bool {
        match self {
            LevelFilter::All => true,
            LevelFilter::Original => level.number.is_some(),
            LevelFilter::Custom => level.number.is_none(),
        }
    }
}

/// The levels of ours won, by their folder's name, kept in the settings: never part of the campaign's `Progress`.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct CustomWon(pub std::collections::BTreeSet<String>);

/// The original's `SAVGAM00.HDR` the progress is also written to; None: without original files, no such file, or
/// a headless run (never written by captures, like the settings).
#[derive(Resource, Default)]
pub struct OriginalCampaign(pub Option<PathBuf>);

pub struct CampaignPlugin;

impl Plugin for CampaignPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<OriginalCampaign>()
            .add_systems(Startup, merge_original)
            .add_systems(Update, store_progress);
    }
}

/// At launch: the original's progress merged into ours.
fn merge_original(
    levels: Res<LevelList>,
    mut progress: ResMut<Progress>,
    mut file: ResMut<OriginalCampaign>,
) {
    if !levels.original_files {
        return;
    }
    let Some(path) = levels
        .originals()
        .first()
        .and_then(|f| f.parent())
        .and_then(original_file)
        .filter(|p| p.exists())
    else {
        return;
    };
    if let Some(theirs) = read_original(&path) {
        *progress.bypass_change_detection() = progress.merge(theirs);
    }
    file.0 = (!crate::dev::headless()).then_some(path);
}

/// A progress change is kept in both places.
fn store_progress(
    progress: Res<Progress>,
    file: Res<OriginalCampaign>,
    mut save: MessageWriter<SaveSettings>,
) {
    if !progress.is_changed() || progress.is_added() {
        return;
    }
    save.write(SaveSettings);
    if let Some(path) = &file.0 {
        match write_original(path, &progress) {
            Ok(()) => info!("campaign: progress written to {}", path.display()),
            Err(e) => warn!("campaign: cannot write {} ({e})", path.display()),
        }
    }
}

/// The install's `levlspc2.dat`, next to its levels.
pub fn campaign_spec(levels: &LevelList) -> Option<pop3_format::objectives::CampaignSpec> {
    let dir = levels.originals().first()?.parent()?;
    let data = std::fs::read(pop3_format::find_file(dir, "levlspc2.dat")?).ok()?;
    pop3_format::objectives::CampaignSpec::parse(&data).ok()
}

impl Progress {
    /// The abilities the campaign's next level starts with: the last won level's, else a new campaign's.
    pub fn next_abilities(
        &self,
        spec: Option<&pop3_format::objectives::CampaignSpec>,
    ) -> Option<game_core::campaign::Abilities> {
        self.abilities
            .or_else(|| spec.map(game_core::campaign::Abilities::new_campaign))
    }
}

/// The abilities a new game on the current level starts with: the campaign's, for a campaign level started from the
/// level list (rev/levels.md "Campaign bonus objectives" [exe]); a level loaded directly keeps its header's.
pub fn start_abilities(
    levels: &LevelList,
    progress: &Progress,
) -> Option<game_core::campaign::Abilities> {
    match levels.kind(levels.index) {
        Some(LevelKind::Campaign(_)) => progress.next_abilities(campaign_spec(levels).as_ref()),
        _ => None,
    }
}

/// The campaign level a game is on, if it is one: a new game or a save on that level.
pub fn playing_campaign(levels: &LevelList, start: Option<crate::menu::Start>) -> Option<u8> {
    match levels.kind(levels.index) {
        Some(LevelKind::Campaign(n)) if plays_a_level(start) => Some(n),
        _ => None,
    }
}

/// The level of ours a game is on, if it is one, by the same rule.
pub fn playing_custom(levels: &LevelList, start: Option<crate::menu::Start>) -> Option<&str> {
    let level = levels.custom_at(levels.index)?;
    plays_a_level(start).then_some(level.folder.as_str())
}

/// Not a sandbox.
pub fn plays_a_level(start: Option<crate::menu::Start>) -> bool {
    use crate::menu::Start;
    matches!(start, Some(Start::NewGame | Start::Saved))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(names: &[&str]) -> Vec<PathBuf> {
        names
            .iter()
            .map(|n| PathBuf::from("/x/levels").join(n))
            .collect()
    }

    #[test]
    fn campaign_is_2001_to_2025_and_28_to_30() {
        assert_eq!(kind(Path::new("levl2001.dat")), LevelKind::Campaign(1));
        assert_eq!(kind(Path::new("LEVL2025.DAT")), LevelKind::Campaign(25));
        assert_eq!(kind(Path::new("levl2026.dat")), LevelKind::Other);
        assert_eq!(kind(Path::new("levl2028.dat")), LevelKind::Campaign(28));
        assert_eq!(kind(Path::new("levl2079.dat")), LevelKind::Tutorial(1));
        assert_eq!(kind(Path::new("levl2080.dat")), LevelKind::Other);
        assert_eq!(kind(Path::new("levl0001.dat")), LevelKind::Other);
        assert_eq!(kind(Path::new("levlspc2.dat")), LevelKind::Other);
    }

    #[test]
    fn the_tutorial_is_found_if_present() {
        assert_eq!(tutorial(&files(&["levl2001.dat", "levl2079.dat"])), Some(1));
        assert_eq!(tutorial(&files(&["levl2001.dat", "levl2080.dat"])), None);
    }

    #[test]
    fn a_new_campaign_opens_level_1_only() {
        let p = Progress::default();
        assert!(p.available(1) && !p.available(2));
        assert_eq!(p.focus(&[1, 2, 3]), Some(0));
    }

    #[test]
    fn a_win_opens_the_next_level_and_moves_the_focus() {
        let mut p = Progress::default();
        p.win(1);
        assert!(p.won(1) && p.available(2) && !p.available(3));
        assert_eq!(p.focus(&[1, 2, 3]), Some(1));
        p.win(30);
        assert!(p.won(30), "the last level opens nothing past it");
        let all_won = Progress {
            won: 0b111,
            reached: 0b111,
            abilities: None,
            ..Progress::default()
        };
        assert_eq!(
            all_won.focus(&[1, 2, 3]),
            Some(2),
            "everything won: the last one"
        );
    }

    #[test]
    fn the_campaign_branches_as_traced() {
        let won = |levels: &[u8]| Progress {
            won: levels.iter().map(|&l| bit(l)).sum(),
            reached: 1,
            abilities: None,
            ..Progress::default()
        };
        let mut p = won(&(1..=14).collect::<Vec<_>>());
        p.win(15);
        assert!(
            (16..=19).all(|l| p.available(l)) && !p.available(20),
            "15 opens 16-19"
        );
        let mut p = won(&[1, 3]);
        p.win(2);
        assert!(p.available(4) && !p.available(5), "past those won already");
        let mut p = won(&[16]);
        p.win(17);
        assert!(p.available(18) && p.available(20), "16 and 17: 20 joins");
        assert!(!p.available(19) && !p.available(21));
        let mut p = won(&[16, 17, 18]);
        p.win(19);
        assert!(p.available(20) && p.available(21));
        let mut p = won(&[16, 18, 19]);
        p.win(21);
        assert!(
            (16..=19).all(|l| p.available(l)) && !p.available(20),
            "20 next without 17: back to 16-19"
        );
        let mut p = won(&[16, 17, 18, 19, 20]);
        p.win(21);
        assert!(p.available(22));
        let mut p = won(&[23]);
        p.win(22);
        assert!(p.available(24) && !p.available(25), "the first not won");
        let mut p = won(&[1, 2]);
        p.lose();
        assert!(p.available(3), "lost: the first not won");
    }

    #[test]
    fn merge_keeps_what_either_opened() {
        let a = Progress {
            won: 0b1,
            reached: 0b10,
            abilities: None,
            ..Progress::default()
        };
        let b = Progress {
            won: 0b0,
            reached: 0b101,
            abilities: None,
            ..Progress::default()
        };
        assert_eq!(
            a.merge(b),
            Progress {
                won: 0b1,
                reached: 0b111,
                abilities: None,
                ..Progress::default()
            }
        );
    }

    #[test]
    fn campaign_file_round_trip_keeps_unknown_bits() {
        let mut c = Campaign::default();
        c.flags[0] = LevelFlags(0x209);
        c.flags[4] = LevelFlags(0x6);
        let p = Progress::from_campaign(&c);
        assert_eq!(
            p,
            Progress {
                won: 0b1,
                reached: 0b10000,
                abilities: None,
                marks: std::array::from_fn(|i| if i == 0 { 0x208 } else { 0 }),
            }
        );
        let mut more = p;
        more.win(5);
        more.mark(5, 0x1408);
        let out = more.onto(&c);
        assert_eq!(out.flags[0], LevelFlags(0x209));
        assert_eq!(out.flags[4], LevelFlags(0x40F), "only the bits known");
        assert_eq!(out.flags[5], LevelFlags(0x4));
        assert_eq!(out.current, 5, "the first available level not won");
    }

    #[test]
    fn writes_only_into_an_existing_file() {
        let dir =
            std::env::temp_dir().join(format!("open-populous-campaign-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("SAVGAM00.HDR");
        let _ = std::fs::remove_file(&path);
        assert!(write_original(&path, &Progress::default()).is_err());
        assert!(!path.exists(), "never created");
        std::fs::write(&path, vec![0u8; pop3_format::campaign::FILE_SIZE]).unwrap();
        let mut p = Progress::default();
        p.win(1);
        write_original(&path, &p).unwrap();
        assert_eq!(read_original(&path), Some(p));
    }

    #[test]
    fn level_page_lists_the_campaign_locked_past_progress() {
        let f = LevelList {
            files: files(&[
                "levl2001.dat",
                "levl2002.dat",
                "levl2079.dat",
                "levl2003.dat",
            ]),
            ..LevelList::default()
        };
        let mut p = Progress::default();
        p.win(1);
        let e = level_entries(&f, &p, &CustomWon::default(), |t| {
            if t == 640 {
                "Two".into()
            } else {
                String::new()
            }
        });
        assert_eq!(
            e.iter()
                .map(|e| (e.number, e.index, e.available))
                .collect::<Vec<_>>(),
            vec![(Some(1), 0, true), (Some(2), 1, true), (Some(3), 3, false)]
        );
        assert_eq!(
            (e[0].title(true), e[1].title(true)),
            ("Level 1".into(), "02 : Two".into())
        );
        assert_eq!(
            (name_text(0), name_text(25), name_text(26)),
            (None, Some(718), None)
        );
        let shown: Vec<&LevelEntry> = e.iter().collect();
        assert_eq!(entry_focus(&shown), 1, "the level after the last won");
    }

    #[test]
    fn a_game_goes_by_its_level_s_name_in_the_player_s_language() {
        let mut l = with_ours();
        l.files = files(&["levl2002.dat", "levl2094.dat", "levl2099.dat", "x.dat"]);
        l.custom.truncate(1);
        let mut at = |index, map_name: &str| {
            l.index = index;
            game_name(&l, map_name, |t| format!("text {t}"))
        };
        assert_eq!(at(0, "Level 2"), "02 : text 640");
        assert_eq!(at(1, "Level 94"), "text 724", "a multiplayer map");
        assert_eq!(at(2, "Level 99"), "Level 99", "no text for it");
        assert_eq!(at(3, "valley"), "valley", "one of ours");
        assert_eq!(at(9, "Generated"), "Generated");
        let sandbox = format!("{}walk", game_core::map::SANDBOX_PREFIX);
        assert_eq!(at(0, &sandbox), sandbox);
        l.index = 0;
        let nothing = |_| String::new();
        assert_eq!(game_name(&l, "Level 2", nothing), "Level 2", "no texts");
    }

    /// The campaign's first two levels, then ours: "valley", then "Bay".
    fn with_ours() -> LevelList {
        let ours = |folder: &str, name: &str| crate::world::CustomLevel {
            folder: folder.into(),
            name: name.into(),
            ..Default::default()
        };
        LevelList {
            files: files(&["levl2001.dat", "levl2002.dat", "x.dat", "y.dat"]),
            custom: vec![ours("a", "valley"), ours("b", "Bay")],
            ..LevelList::default()
        }
    }

    #[test]
    fn ours_come_after_the_campaign_by_name_never_locked() {
        let won = CustomWon(["b".to_string()].into());
        let e = level_entries(&with_ours(), &Progress::default(), &won, |_| String::new());
        let titles: Vec<String> = e.iter().map(|e| e.title(true)).collect();
        assert_eq!(
            titles,
            ["Level 1", "Level 2", "Bay (custom, won)", "valley (custom)"]
        );
        assert_eq!(e[2].title(false), "Bay (won)");
        assert_eq!(e.iter().map(|e| e.index).collect::<Vec<_>>(), [0, 1, 3, 2]);
        assert!(e[2].available && e[3].available && !e[1].available);
        let shown = |f: LevelFilter| e.iter().filter(|e| f.shows(e)).collect::<Vec<_>>();
        assert_eq!(shown(LevelFilter::Original).len(), 2);
        assert_eq!(entry_focus(&shown(LevelFilter::All)), 0);
        let custom = shown(LevelFilter::Custom);
        assert_eq!((custom.len(), entry_focus(&custom)), (2, 1), "Bay is won");
    }

    #[test]
    fn our_campaign_s_levels_come_first_and_open_one_after_the_other() {
        let mut l = with_ours();
        l.order = vec!["a".into(), "b".into()];
        let listed = |won: &[&str]| -> Vec<(String, bool)> {
            let won = CustomWon(won.iter().map(|w| w.to_string()).collect());
            let e = level_entries(&l, &Progress::default(), &won, |_| String::new());
            let ours = e.iter().filter(|e| e.number.is_none());
            ours.map(|e| (e.name.clone(), e.available)).collect()
        };
        let open = |valley, bay| vec![("valley".to_string(), valley), ("Bay".to_string(), bay)];
        assert_eq!(listed(&[]), open(true, false));
        assert_eq!(listed(&["a"]), open(true, true));
        assert_eq!(listed(&["b"]), open(true, true), "won once, open for good");
        let order = ["c".to_string()];
        assert!(custom_open(&order, &CustomWon::default(), "a"), "not in it");
    }

    #[test]
    fn the_filter_goes_round_both_ways() {
        let f = LevelFilter::All;
        assert_eq!(f.step(false), LevelFilter::Original);
        assert_eq!(f.step(true), LevelFilter::Custom);
        assert_eq!(f.step(false).step(false).step(false), f);
    }

    #[test]
    fn a_level_of_ours_is_played_from_a_new_game_or_a_save_and_is_no_campaign_s() {
        use crate::menu::Start;
        let l = LevelList {
            index: 3,
            ..with_ours()
        };
        assert_eq!(playing_custom(&l, Some(Start::NewGame)), Some("b"));
        assert_eq!(playing_custom(&l, Some(Start::Saved)), Some("b"));
        assert_eq!(playing_custom(&l, Some(Start::SandboxWalk)), None);
        assert_eq!(playing_campaign(&l, Some(Start::NewGame)), None);
        let campaign = LevelList { index: 0, ..l };
        assert_eq!(playing_custom(&campaign, Some(Start::NewGame)), None);
    }

    #[test]
    fn only_a_campaign_level_played_from_a_new_game_or_save_counts() {
        use crate::menu::Start;
        let levels = LevelList {
            files: files(&["levl2001.dat", "levl2079.dat"]),
            index: 0,
            original_files: true,
            ..LevelList::default()
        };
        assert_eq!(playing_campaign(&levels, Some(Start::NewGame)), Some(1));
        assert_eq!(playing_campaign(&levels, Some(Start::Saved)), Some(1));
        assert_eq!(playing_campaign(&levels, Some(Start::SandboxWalk)), None);
        assert_eq!(
            playing_campaign(&LevelList { index: 1, ..levels }, Some(Start::NewGame)),
            None
        );
    }

    #[test]
    fn a_campaign_level_from_the_list_starts_with_the_campaign_s_abilities() {
        let levels = LevelList {
            files: files(&["levl2001.dat", "levl2079.dat"]),
            index: 0,
            original_files: true,
            ..LevelList::default()
        };
        let kept = game_core::campaign::Abilities {
            spells: 4,
            buildings: 2,
            vehicles: 0,
        };
        let progress = Progress {
            abilities: Some(kept),
            ..Progress::default()
        };
        assert_eq!(start_abilities(&levels, &progress), Some(kept));
        assert_eq!(
            start_abilities(
                &LevelList {
                    index: 1,
                    ..levels.clone()
                },
                &progress
            ),
            None,
            "the tutorial keeps its header's"
        );
        assert_eq!(
            start_abilities(&levels, &Progress::default()),
            None,
            "a new campaign without levlspc2.dat: the header's"
        );
    }
}
