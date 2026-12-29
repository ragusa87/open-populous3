//! The drum loops chained under the music (sound.md "Music and drums"): each time a game track starts a random
//! drum bank is chosen, then one loop after the other, each picked from how much the local player is fighting.
//! `audio.rs` starts the drums as a fight does; from there `DrumChain` follows a loop by the next on the audio
//! thread, to the sample.

use crate::audio_source::{Exact, Gains, Panned};
use bevy::audio::{AudioSource, ChannelCount, Decodable, Sample, SampleRate, Source};
use bevy::prelude::*;
use game_core::tribes::Owner;
use game_core::unit::{Action, Unit};
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, AtomicU32, Ordering};
use std::time::Duration;

/// How much the local player is fighting, set by the game every turn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Intensity {
    /// No drums (ours: the original plays its calm loop).
    #[default]
    Calm,
    Attacking,
    Melee,
}

/// Engaged units from which the drums go to the melee loops. A guess (ours), as is scaling by the number of the
/// player's people engaged rather than the original's attacking/in-a-melee flag (docs/todo/sound.md "Sound").
pub const MELEE_ARMY: usize = 5;

/// From how many of `player`'s living people attack, challenge or are in a melee: none calm, a few attacking,
/// `MELEE_ARMY` or more melee.
pub fn fight_intensity<'a>(units: impl IntoIterator<Item = &'a Unit>, player: Owner) -> Intensity {
    let engaged = units
        .into_iter()
        .filter(|u| {
            u.owner == player
                && u.is_alive()
                && matches!(
                    u.action,
                    Action::Attacking { .. } | Action::Challenge { .. } | Action::Melee { .. }
                )
        })
        .count();
    match engaged {
        0 => Intensity::Calm,
        n if n < MELEE_ARMY => Intensity::Attacking,
        _ => Intensity::Melee,
    }
}

/// What the next loop depends on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DrumState {
    /// Loops played in a row at `Melee`.
    melee_loops: u32,
}

impl DrumState {
    /// The bank entry of the next loop, for a bank of `entries`: none calm, 1 attacking, 2 in a melee and every
    /// 4th melee loop 3 when the bank has one. Which loop counts as the 4th is our reading.
    pub fn next(&mut self, now: Intensity, entries: usize) -> Option<usize> {
        let entry = match now {
            Intensity::Calm => None,
            Intensity::Attacking => Some(1),
            Intensity::Melee => {
                self.melee_loops += 1;
                Some(if self.melee_loops.is_multiple_of(4) && entries > 3 {
                    3
                } else {
                    2
                })
            }
        };
        if now != Intensity::Melee {
            self.melee_loops = 0;
        }
        entry.filter(|_| entries > 0).map(|e| e.min(entries - 1))
    }
}

/// What the game and the drums being played tell each other across threads.
#[derive(Debug, Default)]
pub struct DrumLine {
    intensity: AtomicU8,
    /// Loops started x 256 + the last one's entry.
    started: AtomicU32,
}

impl DrumLine {
    pub fn new(intensity: Intensity) -> Arc<Self> {
        let line = DrumLine::default();
        line.set(intensity);
        Arc::new(line)
    }

    /// For the loops to come: the one playing goes on to its end.
    pub fn set(&self, intensity: Intensity) {
        self.intensity.store(intensity as u8, Ordering::Relaxed);
    }

    fn intensity(&self) -> Intensity {
        match self.intensity.load(Ordering::Relaxed) {
            0 => Intensity::Calm,
            1 => Intensity::Attacking,
            _ => Intensity::Melee,
        }
    }

    fn start(&self, entry: usize) {
        let count = (self.started.load(Ordering::Relaxed) >> 8).wrapping_add(1);
        self.started
            .store(count << 8 | (entry as u32 & 0xFF), Ordering::Relaxed);
    }

    /// (loops started after the first, entry of the last one).
    pub fn started(&self) -> (u32, usize) {
        let s = self.started.load(Ordering::Relaxed);
        (s >> 8, (s & 0xFF) as usize)
    }
}

/// The drums of one fight: a bank's loops, one after the other until it is calm.
#[derive(Asset, TypePath)]
pub struct DrumLoops {
    /// By entry.
    pub loops: Vec<AudioSource>,
    /// The loop to begin with, and the state that chose it.
    pub first: usize,
    pub state: DrumState,
    pub line: Arc<DrumLine>,
    pub gains: Arc<Gains>,
}

impl Decodable for DrumLoops {
    type Decoder = Panned<DrumChain<Exact>>;

    fn decoder(&self) -> Self::Decoder {
        let chain = DrumChain::new(
            self.loops.iter().cloned().map(Exact).collect(),
            self.first,
            self.state,
            self.line.clone(),
        );
        Panned::new(chain, self.gains.clone())
    }
}

/// The loops as one sound: the sample after a loop's last is the next one's first. Ends with the loop during which
/// it became calm.
pub struct DrumChain<D: Decodable> {
    loops: Vec<D>,
    playing: D::Decoder,
    state: DrumState,
    line: Arc<DrumLine>,
}

impl<D: Decodable> DrumChain<D> {
    /// `first` is an entry of `loops`.
    pub fn new(loops: Vec<D>, first: usize, state: DrumState, line: Arc<DrumLine>) -> Self {
        DrumChain {
            playing: loops[first].decoder(),
            loops,
            state,
            line,
        }
    }
}

impl<D: Decodable> Iterator for DrumChain<D> {
    type Item = Sample;

    fn next(&mut self) -> Option<Sample> {
        if let Some(s) = self.playing.next() {
            return Some(s);
        }
        let entry = self.state.next(self.line.intensity(), self.loops.len())?;
        let next = self.loops[entry].decoder();
        // Who plays this one was told its format once: another would come out at the wrong speed.
        if (next.sample_rate(), next.channels()) != (self.sample_rate(), self.channels()) {
            return None;
        }
        self.playing = next;
        self.line.start(entry);
        self.playing.next()
    }
}

impl<D: Decodable> Source for DrumChain<D> {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> ChannelCount {
        self.playing.channels()
    }

    fn sample_rate(&self) -> SampleRate {
        self.playing.sample_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Intensity::*;

    /// A loop of `len` samples of one value.
    struct Flat(f32, usize, u32);

    struct Playing(std::iter::RepeatN<Sample>, u32);

    impl Iterator for Playing {
        type Item = Sample;
        fn next(&mut self) -> Option<Sample> {
            self.0.next()
        }
    }

    impl Source for Playing {
        fn current_span_len(&self) -> Option<usize> {
            None
        }
        fn channels(&self) -> ChannelCount {
            1.try_into().unwrap()
        }
        fn sample_rate(&self) -> SampleRate {
            self.1.try_into().unwrap()
        }
        fn total_duration(&self) -> Option<Duration> {
            None
        }
    }

    impl Decodable for Flat {
        type Decoder = Playing;
        fn decoder(&self) -> Playing {
            Playing(std::iter::repeat_n(self.0 as Sample, self.1), self.2)
        }
    }

    fn chain(line: &Arc<DrumLine>, rates: [u32; 4]) -> DrumChain<Flat> {
        let loops = (0..4).map(|i| Flat(i as f32, 3, rates[i])).collect();
        let mut state = DrumState::default();
        let first = state.next(line.intensity(), 4).unwrap();
        DrumChain::new(loops, first, state, line.clone())
    }

    #[test]
    fn loops_follow_each_other_without_a_sample_between() {
        let line = DrumLine::new(Attacking);
        let mut c = chain(&line, [22050; 4]);
        assert_eq!(c.by_ref().take(4).collect::<Vec<_>>(), [1.0; 4]);
        assert_eq!(line.started(), (1, 1));
        line.set(Melee);
        assert_eq!(
            c.by_ref().take(5).collect::<Vec<_>>(),
            [1.0, 1.0, 2.0, 2.0, 2.0],
            "the loop playing ends first"
        );
        line.set(Calm);
        assert_eq!(c.count(), 0, "calm ends them with the loop");
        assert_eq!(line.started(), (2, 2));
    }

    #[test]
    fn a_loop_of_another_format_is_not_chained() {
        let line = DrumLine::new(Attacking);
        let mut c = chain(&line, [22050, 22050, 44100, 22050]);
        assert_eq!(c.next(), Some(1.0));
        line.set(Melee);
        assert_eq!(c.count(), 2);
    }

    fn run(steps: &[Intensity], entries: usize) -> Vec<Option<usize>> {
        let mut s = DrumState::default();
        steps.iter().map(|&i| s.next(i, entries)).collect()
    }

    #[test]
    fn calm_plays_no_drums() {
        assert_eq!(run(&[Calm, Attacking, Calm], 4), vec![None, Some(1), None]);
    }

    #[test]
    fn a_melee_plays_its_loop_and_every_fourth_the_extra_one() {
        let m = |v: &[usize]| v.iter().map(|&e| Some(e)).collect::<Vec<_>>();
        assert_eq!(run(&[Melee; 8], 4), m(&[2, 2, 2, 3, 2, 2, 2, 3]));
        assert_eq!(
            run(&[Melee; 4], 3),
            m(&[2, 2, 2, 2]),
            "a bank without a fourth loop"
        );
        assert_eq!(
            run(&[Melee, Melee, Attacking, Melee, Melee, Melee, Melee], 4),
            m(&[2, 2, 1, 2, 2, 2, 3]),
            "the count restarts"
        );
    }

    #[test]
    fn a_short_bank_never_gives_an_entry_it_lacks() {
        assert_eq!(run(&[Melee], 2), vec![Some(1)]);
        assert_eq!(run(&[Attacking], 0), vec![None]);
    }

    #[test]
    fn the_drums_follow_how_many_of_the_player_s_people_attack() {
        use game_core::id::Id;
        use game_core::tribes::TribeId;
        use game_core::unit::{Target, UnitKind};
        let unit = |id: u32, owner: TribeId, attacking: bool| {
            let mut u = Unit::new(Id::from_raw(id), owner, UnitKind::Brave, (100, 100));
            if attacking {
                u.action = Action::Attacking {
                    target: Target::Unit(Id::from_raw(999)),
                    to: (0, 0),
                };
            }
            u
        };
        let blue = Owner::Tribe(TribeId::Blue);
        let enemies: Vec<Unit> = (0..9).map(|i| unit(i, TribeId::Red, true)).collect();
        assert_eq!(
            fight_intensity(&enemies, blue),
            Calm,
            "only the player's people count"
        );
        let few: Vec<Unit> = (0..MELEE_ARMY as u32)
            .map(|i| unit(i, TribeId::Blue, i > 0))
            .collect();
        assert_eq!(fight_intensity(&few, blue), Attacking);
        let army: Vec<Unit> = (0..MELEE_ARMY as u32)
            .map(|i| unit(i, TribeId::Blue, true))
            .collect();
        assert_eq!(fight_intensity(&army, blue), Melee);
    }
}
