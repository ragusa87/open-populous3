//! `PRAY_AT_HEAD n marker` (rev/ai.md "PRAY_AT_HEAD (task 26)" [exe]): a computer tribe's errand bringing its people
//! praying at a head up to `n`. Each turn: those praying there come off the number and off the quotas each kind has by
//! its `AWAY_*` share, the free ones nearest the marker go, and what is still missing starts the errand again.

use crate::ai::free_follower;
use crate::ai_pick::Skip;
use crate::map::GameMap;
use crate::tribes::TribeId;
use crate::unit::{Action, UnitId, UnitKind, WorshipAt};

/// Errands at once: a tribe's task slots [exe], shared with its other tasks in the original.
const ERRANDS: usize = 10;

/// The kinds in the order those praying come off their quotas and the free ones are taken, each with its
/// `INT_ATTR_AWAY_*` slot; the shaman, first, is one or none rather than a share.
const KINDS: [(UnitKind, usize); 6] = [
    (UnitKind::Shaman, 19),
    (UnitKind::Brave, 11),
    (UnitKind::Spy, 16),
    (UnitKind::Preacher, 13),
    (UnitKind::Firewarrior, 17),
    (UnitKind::Warrior, 12),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct PrayErrand {
    n: usize,
    marker: i32,
    /// The tribe's `AWAY_*` when the script asked, by `KINDS`.
    shares: [i32; KINDS.len()],
}

/// How many of each kind (`KINDS`) to send for `n` in all, `praying` of them there already.
fn quotas(n: usize, shares: [i32; KINDS.len()], mut praying: usize) -> [usize; KINDS.len()] {
    let mut out = shares.map(|s| s.max(0) as usize * n / 100);
    out[0] = (shares[0] != 0) as usize;
    for q in &mut out {
        let off = praying.min(*q);
        *q -= off;
        praying -= off;
    }
    out
}

impl GameMap {
    pub(crate) fn ai_pray_at_head(&mut self, owner: TribeId, n: usize, marker: i32) {
        let Some(i) = self.ai_index(owner) else {
            return;
        };
        let ai = &mut self.ai[i];
        if ai.prayers.len() < ERRANDS {
            let shares = KINDS.map(|(_, slot)| ai.attrs[slot]);
            ai.prayers.push(PrayErrand { n, marker, shares });
        }
    }

    pub(crate) fn tend_ai_prayers(&mut self) {
        for i in 0..self.ai.len() {
            let owner = self.ai[i].owner;
            let errands = std::mem::take(&mut self.ai[i].prayers);
            let left: Vec<PrayErrand> = errands
                .into_iter()
                .filter_map(|e| self.ai_send_to_pray(owner, e))
                .collect();
            self.ai[i].prayers = left;
        }
    }

    /// Sends whom it can; the errand for those still missing, None once done with.
    fn ai_send_to_pray(&mut self, owner: TribeId, errand: PrayErrand) -> Option<PrayErrand> {
        let (x, z) = self.marker_pos(errand.marker)?;
        let at = (x + 256, z + 256);
        let totem = self.totem_at(at)?;
        let t = &self.totems[totem];
        if t.dormant || t.is_exhausted() {
            return None;
        }
        let (shaman_only, there) = (t.shaman_only, WorshipAt::Totem { id: t.id });
        let praying = self
            .units
            .iter()
            .filter(|u| {
                u.owner == owner && u.is_alive() && u.action == Action::Worshipping { at: there }
            })
            .count();
        let missing = errand.n.checked_sub(praying).filter(|&m| m > 0)?;
        let picked = if shaman_only {
            // Nobody else could fill it, whatever AWAY_SHAMAN says [guess].
            self.ai_praying_picks(owner, at, UnitKind::Shaman, 1, &[])
        } else {
            let mut picked = Vec::new();
            for ((kind, _), quota) in
                KINDS
                    .into_iter()
                    .zip(quotas(errand.n, errand.shares, praying))
            {
                let n = quota.min(missing - picked.len());
                picked.extend(self.ai_praying_picks(owner, at, kind, n, &picked));
            }
            let left = missing - picked.len();
            picked.extend(self.ai_pick(at, left, Skip::default(), |u| {
                u.owner == owner
                    && !matches!(u.kind, UnitKind::Shaman | UnitKind::Wildman)
                    && !u.statuses.ghost
                    && free_follower(u)
                    && !picked.contains(&u.id)
            }));
            picked
        };
        for command in self.totem_orders(owner, &picked, totem) {
            self.apply(&command);
        }
        let n = missing - picked.len().min(missing);
        (n > 0).then_some(PrayErrand { n, ..errand })
    }

    /// Up to `n` of `owner`'s free people of `kind` nearest `at`, none of `except`.
    fn ai_praying_picks(
        &self,
        owner: TribeId,
        at: (u16, u16),
        kind: UnitKind,
        n: usize,
        except: &[UnitId],
    ) -> Vec<UnitId> {
        if n == 0 || kind == UnitKind::Shaman && self.ai_free_shaman(owner).is_none() {
            return Vec::new();
        }
        self.ai_pick(at, n, Skip::default(), |u| {
            u.owner == owner
                && u.kind == kind
                && !u.statuses.ghost
                && free_follower(u)
                && !except.contains(&u.id)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::Ticks;

    #[test]
    fn those_praying_come_off_the_quotas_in_order() {
        let shares = [1, 50, 0, 25, 25, 0];
        assert_eq!(quotas(4, shares, 0), [1, 2, 0, 1, 1, 0]);
        assert_eq!(quotas(4, shares, 2), [0, 1, 0, 1, 1, 0]);
        assert_eq!(quotas(4, shares, 9), [0; 6]);
        assert_eq!(
            quotas(1, shares, 0),
            [1, 0, 0, 0, 0, 0],
            "less than one: none"
        );
    }

    /// Markers 11 on a head for all, 12 on a shaman-only one, of a worship sandbox whose blue is a computer's.
    fn map() -> GameMap {
        let mut map = GameMap::sandbox_worship();
        map.ai = vec![crate::ai::NativeAi::new(TribeId::Blue)];
        let cell = |t: &crate::totem::Totem| ((t.x / 512) as u8, (t.z / 512) as u8);
        let mut markers = [(0u8, 0u8); pop3_format::header::MARKERS];
        markers[11] = cell(map.totems.iter().find(|t| !t.shaman_only).unwrap());
        markers[12] = cell(map.totems.iter().find(|t| t.shaman_only).unwrap());
        map.markers = Some(markers);
        map
    }

    fn at_prayer(map: &GameMap) -> Vec<UnitKind> {
        map.units
            .iter()
            .filter(|u| {
                u.owner == TribeId::Blue
                    && matches!(
                        u.action,
                        Action::Walking { .. } | Action::Worshipping { .. }
                    )
            })
            .map(|u| u.kind)
            .collect()
    }

    #[test]
    fn a_number_already_praying_is_not_added_to() {
        let mut map = map();
        map.ai_pray_at_head(TribeId::Blue, 2, 11);
        map.tend_ai_prayers();
        assert_eq!(at_prayer(&map).len(), 2);
        assert!(
            !at_prayer(&map).contains(&UnitKind::Shaman),
            "not asked for"
        );
        assert!(map.ai[0].prayers.is_empty(), "done");
        let praying = |m: &GameMap| {
            m.units
                .iter()
                .filter(|u| matches!(u.action, Action::Worshipping { .. }))
                .count()
        };
        map.run(Ticks::new(300));
        assert_eq!(praying(&map), 2);
        map.ai_pray_at_head(TribeId::Blue, 2, 11);
        map.tend_ai_prayers();
        assert_eq!(at_prayer(&map).len(), 2, "still 2");
        map.ai_pray_at_head(TribeId::Blue, 3, 11);
        map.tend_ai_prayers();
        assert_eq!(at_prayer(&map).len(), 3, "one more");
    }

    #[test]
    fn a_shaman_only_head_gets_the_shaman_and_a_marker_without_a_head_nobody() {
        let mut map = map();
        map.ai_pray_at_head(TribeId::Blue, 1, 99);
        map.tend_ai_prayers();
        assert!(at_prayer(&map).is_empty() && map.ai[0].prayers.is_empty());
        map.ai_pray_at_head(TribeId::Blue, 1, 12);
        map.tend_ai_prayers();
        assert_eq!(at_prayer(&map), [UnitKind::Shaman]);
    }

    #[test]
    fn with_too_few_free_the_errand_goes_on_for_the_rest() {
        let mut map = map();
        let braves: Vec<UnitId> = map
            .units
            .iter()
            .filter(|u| u.owner == TribeId::Blue && u.kind != UnitKind::Shaman)
            .map(|u| u.id)
            .collect();
        for &id in &braves[1..] {
            map.unit_mut(id).unwrap().set_post(Some((0, 0)));
        }
        map.ai_pray_at_head(TribeId::Blue, 2, 11);
        map.tend_ai_prayers();
        assert_eq!((at_prayer(&map).len(), map.ai[0].prayers.len()), (1, 1));
        map.unit_mut(braves[1]).unwrap().set_post(None);
        map.tend_ai_prayers();
        assert_eq!((at_prayer(&map).len(), map.ai[0].prayers.len()), (2, 0));
        for _ in 0..20 {
            map.ai_pray_at_head(TribeId::Blue, 9, 11);
        }
        assert_eq!(map.ai[0].prayers.len(), ERRANDS);
    }
}
