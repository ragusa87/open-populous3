//! More game moments turned into sounds (sound.md "Sound id table"): wood dropped, a discovery claimed, a move
//! refused, the reincarnation site's ground levelled, the battle cries of attack groups, a win and Armageddon's
//! crowds, a flooded building going under, and the pages opening. Like `audio_world`: pure choices, thin systems that compare the map with what they
//! saw last.

use crate::audio::{PlaySound, SoundCue};
use crate::audio_cues::Ordered;
use crate::audio_world::{cells, roll};
use crate::units::PLAYER;
use crate::world::CurrentMap;
use bevy::prelude::*;
use game_core::discovery::Discovery;
use game_core::map::{GameMap, torus_dist2};
use game_core::site::SiteBuildState;
use game_core::time::Tick;
use game_core::tribes::{Owner, TribeId};
use game_core::unit::{Action, Target, Unit, UnitId, UnitKind};
use std::collections::{BTreeMap, BTreeSet};

/// The turn last seen: (a new turn since the last call, a map that went back in time, so another one).
fn advance(last: &mut Option<Tick>, map: &GameMap) -> (bool, bool) {
    let renewed = last.is_some_and(|t| map.now.since(t) < 0);
    let ticked = last.replace(map.now) != Some(map.now);
    (ticked, renewed)
}

/// Pieces a person let go of, `before` carried: those it no longer has while a new piece lies at its feet (one fewer
/// in its hands with none there is wood used or lost in the sea). One sound a piece, as one per 100 wood.
pub fn dropped(before: u8, unit: &Unit, fresh: &[(u16, u16)]) -> usize {
    let gone = before.saturating_sub(unit.carrying) as usize;
    let near = |p: &&(u16, u16)| {
        torus_dist2(**p, (unit.x, unit.z)) <= (pop3_format::WORLD_UNITS_PER_CELL as i64).pow(2)
    };
    gone.min(fresh.iter().filter(near).count())
}

/// Pieces lying in `now` and not in `before`, one for each more at a place.
pub fn fresh_pieces(before: &[(u16, u16)], now: &[(u16, u16)]) -> Vec<(u16, u16)> {
    let mut old: BTreeMap<(u16, u16), usize> = BTreeMap::new();
    before.iter().for_each(|&p| *old.entry(p).or_default() += 1);
    now.iter()
        .filter(|&&p| match old.get_mut(&p) {
            Some(n) if *n > 0 => {
                *n -= 1;
                false
            }
            _ => true,
        })
        .copied()
        .collect()
}

#[derive(Default)]
struct WoodWatch {
    turn: Option<Tick>,
    carrying: BTreeMap<UnitId, u8>,
    pieces: Vec<(u16, u16)>,
}

fn wood_sounds(
    map: Res<CurrentMap>,
    mut watch: Local<WoodWatch>,
    mut sounds: MessageWriter<PlaySound>,
) {
    let map = &map.0;
    let watch = &mut *watch;
    let (ticked, renewed) = advance(&mut watch.turn, map);
    if !ticked {
        return;
    }
    let pieces: Vec<(u16, u16)> = map.wood.iter().map(|w| (w.x, w.z)).collect();
    if !renewed {
        let fresh = fresh_pieces(&watch.pieces, &pieces);
        for (id, &before) in &watch.carrying {
            if let Some(u) = map.unit(*id) {
                for _ in 0..dropped(before, u, &fresh) {
                    sounds.write(PlaySound::at(SoundCue::WoodDropped, cells(u.x, u.z)));
                }
            }
        }
    }
    watch.pieces = pieces;
    watch.carrying = map
        .units
        .iter()
        .filter(|u| u.carrying > 0)
        .map(|u| (u.id, u.carrying))
        .collect();
}

/// How many of `now` `player` was granted after turn `last`.
pub fn claimed(last: Tick, now: &[Discovery], player: TribeId) -> usize {
    now.iter()
        .filter(|d| d.owner == player && d.granted.since(last) >= 0)
        .count()
}

/// A discovery of the player's claimed, flat, as it is granted (its cinematic starts 6 turns later).
fn discovery_sounds(
    map: Res<CurrentMap>,
    mut last: Local<Option<Tick>>,
    mut sounds: MessageWriter<PlaySound>,
) {
    let before = *last;
    let (ticked, renewed) = advance(&mut last, &map.0);
    if let Some(before) = before.filter(|_| ticked && !renewed)
        && claimed(before, &map.0.discoveries, PLAYER) > 0
    {
        sounds.write(PlaySound::flat(SoundCue::DiscoveryClaimed));
    }
}

/// A unit blocked this many turns or less after the player's order says so (sound.md "Sound id table", 0xE1).
pub const REFUSED_WITHIN: i32 = 2;

/// What `unit`, stranded since this turn, says to an order given at `ordered`: the shaman her own line. The order
/// itself is carried out on the turn after the click.
pub fn refusal(unit: &Unit, ordered: Option<Tick>, now: Tick) -> Option<SoundCue> {
    let soon = ordered.is_some_and(|t| (0..=REFUSED_WITHIN + 1).contains(&now.since(t)));
    (soon && unit.owner == Owner::Tribe(PLAYER)).then_some(match unit.kind {
        UnitKind::Shaman => SoundCue::ShamanNoEntry,
        _ => SoundCue::NoEntry,
    })
}

#[derive(Default)]
struct RefusalWatch {
    turn: Option<Tick>,
    ordered: Option<Tick>,
    stranded: BTreeSet<UnitId>,
}

/// The player's people finding no way to where they were just sent: each line once an order, however many are stuck.
fn refusal_sounds(
    map: Res<CurrentMap>,
    mut orders: MessageReader<Ordered>,
    mut watch: Local<RefusalWatch>,
    mut sounds: MessageWriter<PlaySound>,
) {
    let map = &map.0;
    let watch = &mut *watch;
    if orders.read().count() > 0 {
        watch.ordered = Some(map.now);
        // Someone stuck already is blocked again by a new order.
        watch.stranded.clear();
    }
    let (ticked, _) = advance(&mut watch.turn, map);
    if !ticked {
        return;
    }
    let stuck = |u: &&Unit| matches!(u.action, Action::Stranded { .. });
    let mut said = BTreeSet::new();
    for u in map.units.iter().filter(stuck) {
        if !watch.stranded.contains(&u.id)
            && let Some(cue) = refusal(u, watch.ordered, map.now)
            && said.insert(cue)
        {
            sounds.write(PlaySound::at(cue, cells(u.x, u.z)));
        }
    }
    if !said.is_empty() {
        watch.ordered = None;
    }
    watch.stranded = map.units.iter().filter(stuck).map(|u| u.id).collect();
}

/// Whether a shaman is levelling her site's ground, in the ritual that builds it.
pub fn levelling(unit: &Unit) -> bool {
    matches!(
        unit.action,
        Action::BuildingSite(SiteBuildState::Levelling(_))
    )
}

/// The reincarnation site's ground being prepared: once, as the levelling starts [guess: once, not on each of its
/// turns].
fn levelling_sounds(
    map: Res<CurrentMap>,
    mut before: Local<BTreeSet<UnitId>>,
    mut sounds: MessageWriter<PlaySound>,
) {
    let mut now = BTreeSet::new();
    for u in map.0.units.iter().filter(|u| levelling(u)) {
        if !before.contains(&u.id) {
            sounds.write(PlaySound::at(SoundCue::SitePrepared, cells(u.x, u.z)));
        }
        now.insert(u.id);
    }
    *before = now;
}

/// An attack group is ready to cry once it is this far (world units) from its target, and cries under `CRY_NEAR`
/// (sound.md "Sound id table").
pub const CRY_FAR: i64 = 0xA00;
pub const CRY_NEAR: i64 = 0x600;

/// An attack group [guess]: the people of one tribe attacking the same person or building.
type Group = (TribeId, bool, u32);

/// Each attack group's nearest person to its target: its squared distance, its place, and how many attack.
pub fn attack_groups(map: &GameMap) -> BTreeMap<Group, (i64, (u16, u16), usize)> {
    let mut groups: BTreeMap<Group, (i64, (u16, u16), usize)> = BTreeMap::new();
    for u in &map.units {
        let (Action::Attacking { target, to }, Some(tribe)) = (u.action, u.owner.tribe()) else {
            continue;
        };
        let group = match target {
            Target::Unit(id) => (tribe, false, id.raw()),
            Target::Building(id) => (tribe, true, id.raw()),
        };
        let at = (u.x, u.z);
        let far = torus_dist2(at, to);
        let g = groups.entry(group).or_insert((far, at, 0));
        if far < g.0 {
            (g.0, g.1) = (far, at);
        }
        g.2 += 1;
    }
    groups
}

/// The battle cries this turn, where and by how many: a group ready to cry (`ready`) coming near its target cries,
/// once until it has been far again.
pub fn battle_cries(
    ready: &mut BTreeSet<Group>,
    groups: &BTreeMap<Group, (i64, (u16, u16), usize)>,
) -> Vec<((u16, u16), u8)> {
    ready.retain(|g| groups.contains_key(g));
    let mut cries = Vec::new();
    for (&group, &(far, at, people)) in groups {
        if far > CRY_FAR * CRY_FAR {
            ready.insert(group);
        } else if far < CRY_NEAR * CRY_NEAR && ready.remove(&group) {
            cries.push((at, people.min(4) as u8));
        }
    }
    cries
}

/// Chances in a turn, 1 in this many: the winner's cheer and the gathering crowd's (sound.md "Sound id table": 50 %).
const CHEER_ODDS: u64 = 2;
/// A tribe's yell while Armageddon is fought [guess: the original's odds are not traced].
const YELL_ODDS: u64 = 16;

/// The yell of a tribe with `fighters` left in Armageddon (sound.md "Sound id table").
pub fn crowd_yell(fighters: usize) -> Option<SoundCue> {
    match fighters {
        0 => None,
        1..6 => Some(SoundCue::BattleCry(1)),
        6..18 => Some(SoundCue::BattleCry(2)),
        _ => Some(SoundCue::BattleCry(3)),
    }
}

/// The crowds this turn: the player's people cheering their win, Armageddon's gathering cheering [guess: its waiting
/// phase is the original's sub-state 2], then its fighters yelling, tribe by tribe.
pub fn crowds(map: &GameMap, draw: impl Fn(u64) -> u64) -> Vec<(SoundCue, Option<(u16, u16)>)> {
    use game_core::armageddon::Phase;
    let mut cues = Vec::new();
    if map.outcome.is_some_and(|o| o.winner == Some(PLAYER)) {
        if draw(0).is_multiple_of(CHEER_ODDS) {
            cues.push((SoundCue::BattleCry(4), None));
        }
        return cues;
    }
    let Some(m) = map.armageddon_match() else {
        return cues;
    };
    match m.phase {
        Phase::Arriving { .. } => {}
        Phase::Gathering(_) => {
            if draw(0).is_multiple_of(CHEER_ODDS) {
                cues.push((SoundCue::BattleCry(4), Some(m.at)));
            }
        }
        Phase::Fighting(_) => {
            for tribe in m.standing() {
                let fighters = map
                    .units
                    .iter()
                    .filter(|u| u.owner == tribe && u.is_alive())
                    .count();
                if draw(1 + tribe.as_usize() as u64).is_multiple_of(YELL_ODDS) {
                    cues.extend(crowd_yell(fighters).map(|cue| (cue, Some(m.at))));
                }
            }
        }
    }
    cues
}

#[derive(Default)]
struct CryWatch {
    turn: Option<Tick>,
    ready: BTreeSet<Group>,
}

fn cry_sounds(
    map: Res<CurrentMap>,
    mut watch: Local<CryWatch>,
    mut sounds: MessageWriter<PlaySound>,
) {
    let map = &map.0;
    let watch = &mut *watch;
    let (ticked, renewed) = advance(&mut watch.turn, map);
    if renewed {
        watch.ready.clear();
    }
    if !ticked {
        return;
    }
    for ((x, z), people) in battle_cries(&mut watch.ready, &attack_groups(map)) {
        sounds.write(PlaySound::at(SoundCue::BattleCry(people), cells(x, z)));
    }
    let turn = map.now.to_wire() as u64;
    for (cue, at) in crowds(map, |n| roll(turn, 0x30 + n)) {
        sounds.write(match at {
            Some((x, z)) => PlaySound::at(cue, cells(x, z)),
            None => PlaySound::flat(cue),
        });
    }
}

/// What of the map ends or begins with a crash: compared turn by turn (`crashes`).
#[derive(Clone, Debug, Default)]
pub struct Standing {
    /// The tribes gone out, and the reincarnation sites whose pillars started sinking.
    out: BTreeSet<TribeId>,
    sinking: BTreeSet<TribeId>,
    /// Firebolts in flight that will hit.
    bolts: BTreeMap<u32, (u16, u16)>,
    angels: BTreeMap<UnitId, (u16, u16)>,
    wildmen: BTreeMap<UnitId, (u16, u16)>,
    armageddon: Option<(u16, u16)>,
}

pub fn standing(map: &GameMap) -> Standing {
    let of = |kind: UnitKind| {
        map.units
            .iter()
            .filter(|u| u.kind == kind)
            .map(|u| (u.id, (u.x, u.z)))
            .collect()
    };
    Standing {
        out: TribeId::ALL
            .into_iter()
            .filter(|t| map.tribe_state[t.as_usize()].out.is_some())
            .collect(),
        sinking: map
            .sites
            .iter()
            .filter(|s| s.sunk.is_some())
            .map(|s| s.owner)
            .collect(),
        bolts: map
            .bolts
            .iter()
            .filter(|(_, b)| b.hits)
            .map(|(id, b)| (id.raw(), b.at))
            .collect(),
        angels: of(UnitKind::AngelOfDeath),
        wildmen: of(UnitKind::Wildman),
        armageddon: map.armageddon(),
    }
}

/// A tribe going out before this turn is not told (sound.md "Sound id table", 0xA2).
pub const TOLD_OUT_AFTER: u32 = 32;

/// The sounds between two turns, `None` heard flat: a tribe out thunders twice, its site's pillars sink; a firebolt
/// bursts where it was last; an Angel of Death appears with a blast and goes with one heard everywhere; Armageddon
/// rumbles as it starts and as its arena rises (ours carves it on the same turn), and sweeps the wildmen and angels
/// off the map, each with a poof.
pub fn crashes(
    before: &Standing,
    now: &Standing,
    map: &GameMap,
) -> Vec<(SoundCue, Option<(u16, u16)>)> {
    let mut cues = Vec::new();
    if map.now.to_wire() > TOLD_OUT_AFTER {
        for _ in now.out.difference(&before.out) {
            cues.extend([(SoundCue::Thunder, None); 2]);
        }
    }
    for tribe in now.sinking.difference(&before.sinking) {
        let site = map.sites.iter().find(|s| s.owner == *tribe);
        cues.extend(site.map(|s| (SoundCue::RockSink, Some((s.x, s.z)))));
    }
    let gone = |b: &BTreeMap<UnitId, (u16, u16)>, n: &BTreeMap<UnitId, (u16, u16)>| {
        b.iter()
            .filter(|(id, _)| !n.contains_key(id))
            .map(|(_, at)| *at)
            .collect::<Vec<_>>()
    };
    let left = gone(&before.angels, &now.angels);
    if let (None, Some(at)) = (before.armageddon, now.armageddon) {
        cues.push((SoundCue::VolcanoRumble, Some(at)));
        cues.push((SoundCue::VolcanoRise, Some(at)));
        let swept = gone(&before.wildmen, &now.wildmen);
        cues.extend(
            left.into_iter()
                .chain(swept)
                .map(|at| (SoundCue::GhostDie, Some(at))),
        );
    } else {
        cues.extend(left.iter().map(|_| (SoundCue::BlastImpact, None)));
    }
    cues.extend(
        gone(&now.angels, &before.angels)
            .into_iter()
            .map(|at| (SoundCue::BlastImpact, Some(at))),
    );
    cues.extend(
        before
            .bolts
            .iter()
            .filter(|(id, _)| !now.bolts.contains_key(id))
            .map(|(_, &at)| (SoundCue::BlastImpact, Some(at))),
    );
    cues
}

#[derive(Default)]
struct CrashWatch {
    turn: Option<Tick>,
    seen: Standing,
}

fn crash_sounds(
    map: Res<CurrentMap>,
    mut watch: Local<CrashWatch>,
    mut sounds: MessageWriter<PlaySound>,
) {
    let map = &map.0;
    let watch = &mut *watch;
    let first = watch.turn.is_none();
    let (ticked, renewed) = advance(&mut watch.turn, map);
    if !ticked {
        return;
    }
    let now = standing(map);
    if !first && !renewed {
        sounds.write_batch(
            crashes(&watch.seen, &now, map)
                .into_iter()
                .map(|(cue, at)| match at {
                    Some((x, z)) => PlaySound::at(cue, cells(x, z)),
                    None => PlaySound::flat(cue),
                }),
        );
    }
    watch.seen = now;
}

/// Turns between two rumbles of a flooded building going under [exe], the first as it starts.
pub const SINK_RUMBLE: u32 = 32;

/// The buildings going under that rumble this turn, where they stand.
pub fn sinking_rumbles(map: &GameMap) -> Vec<(u16, u16)> {
    use game_core::foundation::{Collapse, SINK_TICKS};
    map.buildings
        .iter()
        .filter(|b| match &b.collapse {
            Some(Collapse::Sinking { left }) => {
                (SINK_TICKS.get() - left.left().get()).is_multiple_of(SINK_RUMBLE)
            }
            _ => false,
        })
        .map(|b| b.centre())
        .collect()
}

fn sinking_sounds(
    map: Res<CurrentMap>,
    mut last: Local<Option<Tick>>,
    mut sounds: MessageWriter<PlaySound>,
) {
    if advance(&mut last, &map.0).0 {
        for (x, z) in sinking_rumbles(&map.0) {
            sounds.write(PlaySound::at(SoundCue::StoneRise, cells(x, z)));
        }
    }
}

/// A page turning as the message dialog opens [guess: which pages the original turns is not traced].
fn dialog_sounds(
    map: Res<CurrentMap>,
    mut open: Local<bool>,
    mut sounds: MessageWriter<PlaySound>,
) {
    let now = map.0.messages.dialog().is_some();
    if now && !std::mem::replace(&mut *open, now) {
        sounds.write(PlaySound::flat(SoundCue::PageTurn));
    }
    *open = now;
}

pub struct AudioMomentsPlugin;

impl Plugin for AudioMomentsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                wood_sounds,
                discovery_sounds,
                refusal_sounds,
                levelling_sounds,
                cry_sounds,
                crash_sounds,
                sinking_sounds,
                dialog_sounds,
            )
                .in_set(crate::menu::Gameplay),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::building::Reward;
    use game_core::id::Id;
    use game_core::spell_book::SpellKind;
    use game_core::time::{Countdown, Ticks};

    fn person(id: u32, owner: TribeId, kind: UnitKind, at: (u16, u16)) -> Unit {
        Unit::new(Id::from_raw(id), owner, kind, at)
    }

    #[test]
    fn wood_put_down_sounds_and_wood_used_does_not() {
        let mut u = person(1, PLAYER, UnitKind::Brave, (1000, 1000));
        let fresh = fresh_pieces(&[(1000, 1000)], &[(1000, 1000), (1000, 1000), (9000, 1000)]);
        assert_eq!(fresh, [(1000, 1000), (9000, 1000)], "one more at its feet");
        assert_eq!(dropped(1, &u, &fresh), 1);
        assert_eq!(dropped(1, &u, &[(9000, 1000)]), 0, "used, not dropped");
        u.carrying = 1;
        assert_eq!(dropped(1, &u, &fresh), 0, "still carried");
    }

    #[test]
    fn a_discovery_is_claimed_the_turn_it_is_granted_to_the_player() {
        let d = |owner, turn| Discovery {
            owner,
            reward: Reward::Spell(SpellKind::Swamp),
            from: (0, 0),
            granted: Tick::ZERO + Ticks::new(turn),
        };
        let last = Tick::ZERO + Ticks::new(10);
        assert_eq!(claimed(last, &[d(PLAYER, 9), d(PLAYER, 10)], PLAYER), 1);
        assert_eq!(claimed(last, &[d(TribeId::Red, 10)], PLAYER), 0);
    }

    #[test]
    fn a_move_refused_right_after_the_click_is_told_by_the_players_people_only() {
        let at = |t| Tick::ZERO + Ticks::new(t);
        let brave = person(1, PLAYER, UnitKind::Brave, (0, 0));
        let shaman = person(2, PLAYER, UnitKind::Shaman, (0, 0));
        let red = person(3, TribeId::Red, UnitKind::Brave, (0, 0));
        let said = |u: &Unit, now| refusal(u, Some(at(5)), at(now));
        assert_eq!(said(&brave, 6), Some(SoundCue::NoEntry));
        assert_eq!(said(&shaman, 8), Some(SoundCue::ShamanNoEntry));
        assert_eq!(said(&brave, 9), None, "stuck later on its way");
        assert_eq!(said(&red, 6), None);
        assert_eq!(refusal(&brave, None, at(6)), None);
    }

    #[test]
    fn the_site_is_prepared_while_its_ground_is_levelled() {
        let mut u = person(1, PLAYER, UnitKind::Shaman, (0, 0));
        assert!(!levelling(&u));
        u.action = Action::BuildingSite(SiteBuildState::Levelling(Countdown::new(Ticks::new(3))));
        assert!(levelling(&u));
    }

    #[test]
    fn a_tribe_out_a_bolt_landing_and_an_angel_gone_crash() {
        let map = GameMap::sandbox_walk();
        let mut late = map.clone();
        late.now = Tick::ZERO + Ticks::new(100);
        let was = standing(&map);
        assert!(crashes(&was, &was, &late).is_empty());
        let mut now = was.clone();
        now.out.insert(TribeId::Red);
        assert_eq!(
            crashes(&was, &now, &late),
            [(SoundCue::Thunder, None); 2],
            "twice, flat"
        );
        assert!(crashes(&was, &now, &map).is_empty(), "not at the start");
        let mut shot = was.clone();
        shot.bolts.insert(9, (512, 1024));
        let at = Some((512, 1024));
        assert!(crashes(&was, &shot, &late).is_empty(), "still flying");
        assert_eq!(crashes(&shot, &was, &late), [(SoundCue::BlastImpact, at)]);
        let mut angel = was.clone();
        angel.angels.insert(Id::from_raw(9), (512, 1024));
        assert_eq!(crashes(&was, &angel, &late), [(SoundCue::BlastImpact, at)]);
        assert_eq!(
            crashes(&angel, &was, &late),
            [(SoundCue::BlastImpact, None)]
        );
    }

    #[test]
    fn a_flooded_building_rumbles_every_32_turns() {
        let mut map = GameMap::sandbox_buildings();
        assert!(sinking_rumbles(&map).is_empty());
        let mut left = game_core::time::Countdown::new(game_core::foundation::SINK_TICKS);
        let mut heard = Vec::new();
        for turn in 0..80 {
            map.buildings[0].collapse = Some(game_core::foundation::Collapse::Sinking { left });
            if !sinking_rumbles(&map).is_empty() {
                heard.push(turn);
            }
            left.tick();
        }
        assert_eq!(heard, [0, 32, 64]);
    }

    #[test]
    fn armageddon_rumbles_and_sweeps_the_wildmen_away() {
        let map = GameMap::sandbox_walk();
        let (mut was, mut now) = (Standing::default(), Standing::default());
        was.wildmen.insert(Id::from_raw(9), (512, 1024));
        now.armageddon = Some((0, 0));
        assert_eq!(
            crashes(&was, &now, &map),
            [
                (SoundCue::VolcanoRumble, Some((0, 0))),
                (SoundCue::VolcanoRise, Some((0, 0))),
                (SoundCue::GhostDie, Some((512, 1024))),
            ]
        );
        assert!(
            crashes(&was, &Standing::default(), &map).is_empty(),
            "a wildman gone otherwise has its own sound"
        );
    }

    #[test]
    fn a_group_cries_once_as_it_closes_in_by_its_size() {
        let mut map = GameMap::sandbox_walk();
        map.units.clear();
        let to = (20_000, 20_000);
        for k in 0..5 {
            let mut u = person(100 + k, PLAYER, UnitKind::Warrior, (24_000, 20_000));
            u.action = Action::Attacking {
                target: Target::Unit(UnitId::from_raw(7)),
                to,
            };
            map.units.push(u);
        }
        let mut ready = BTreeSet::new();
        let mut cries = |map: &GameMap| battle_cries(&mut ready, &attack_groups(map));
        assert!(cries(&map).is_empty(), "far");
        map.units[0].x = 22_000;
        assert!(cries(&map).is_empty(), "neither far nor near");
        map.units[0].x = 21_000;
        assert_eq!(cries(&map), [((21_000, 20_000), 4)]);
        assert!(cries(&map).is_empty(), "once");
    }

    #[test]
    fn a_group_that_starts_near_never_cries() {
        let mut ready = BTreeSet::new();
        let near = BTreeMap::from([((PLAYER, false, 7), (100, (0, 0), 1))]);
        assert!(battle_cries(&mut ready, &near).is_empty());
    }

    #[test]
    fn the_player_s_win_cheers_half_the_turns() {
        let mut map = GameMap::sandbox_walk();
        assert!(crowds(&map, |_| 0).is_empty());
        map.declare_outcome(Some(PLAYER), game_core::outcome::Reason::Scripted);
        assert_eq!(crowds(&map, |_| 0), [(SoundCue::BattleCry(4), None)]);
        assert!(crowds(&map, |_| 1).is_empty());
        assert_eq!(crowd_yell(0), None);
        assert_eq!(crowd_yell(5), Some(SoundCue::BattleCry(1)));
        assert_eq!(crowd_yell(6), Some(SoundCue::BattleCry(2)));
        assert_eq!(crowd_yell(18), Some(SoundCue::BattleCry(3)));
    }
}
