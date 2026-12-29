//! Our own words for the Encyclopaedia (`assets/lang/encyclopaedia/<code>.ftl`), for a game without the original's texts.

use crate::texts;

/// The last topics, the tools of levels where the land is shaped before play, share a page.
const SHAPING: usize = 77;

/// Our text for topic `n`, in the language in use.
pub fn text(n: usize) -> &'static str {
    texts::find(&key(n)).unwrap_or_default()
}

fn key(n: usize) -> String {
    format!("topic-{}", n.min(SHAPING))
}

#[cfg(test)]
mod tests {
    use super::super::markup::{Style, parse};
    use super::super::topics::COUNT;
    use super::*;
    use crate::language::Language;

    const WRITTEN: [Language; 3] = [Language::English, Language::French, Language::German];

    fn text_in(language: Language, n: usize) -> &'static str {
        texts::find_in(language, &key(n)).unwrap()
    }

    #[test]
    fn a_page_links_and_rates_the_same_in_every_language() {
        let marks = |language, n| {
            let mut found: Vec<String> = parse(text_in(language, n))
                .iter()
                .flatten()
                .flatten()
                .filter_map(|p| match p.style {
                    // Not its place among the links: another language orders its words its own way.
                    Style::Link { topic, .. } => Some(format!("to {topic}")),
                    Style::Picture(n) => Some(format!("picture {n}")),
                    _ => None,
                })
                .collect();
            found.sort();
            found.dedup();
            found
        };
        for n in 0..COUNT {
            let english = marks(Language::English, n);
            assert!(WRITTEN.iter().all(|&l| marks(l, n) == english), "topic {n}");
            let title = |l| text_in(l, n).starts_with("<t>");
            assert!(WRITTEN.into_iter().all(title), "topic {n}");
        }
    }

    #[test]
    fn every_topic_has_a_title_and_links_that_lead_somewhere() {
        for n in 0..COUNT {
            let lines = parse(text(n));
            assert!(lines.len() > 1, "topic {n}: a title and a text");
            let pieces: Vec<_> = lines.iter().flatten().flatten().collect();
            assert_eq!(pieces[0].style, Style::Title, "topic {n}");
            for p in pieces {
                assert!(!p.text.contains(['<', '>']), "topic {n}: {}", p.text);
                if let Style::Link { topic, .. } = p.style {
                    assert!(topic < COUNT && topic != n, "topic {n} to {topic}");
                }
            }
        }
    }

    /// A follower's page ends with its life, blows and speed in 12ths of the best follower's, by our own balance.
    #[test]
    fn the_followers_ratings_follow_the_balance() {
        use game_core::unit::UnitKind as K;
        let b = game_core::balance::Balance::ours();
        let all = [
            (40, K::Shaman, b.units.shaman),
            (41, K::Brave, b.units.brave),
            (42, K::Warrior, b.units.warrior),
            (43, K::Firewarrior, b.units.firewarrior),
            (44, K::Preacher, b.units.preacher),
            (45, K::Spy, b.units.spy),
        ]
        .map(|(n, k, life)| {
            let values = [life as i32, b.fight_damage.of(k) as i32, b.speeds.of(k)];
            (n, values)
        });
        for (n, values) in all {
            let want: Vec<usize> = (0..3)
                .map(|i| {
                    let best = all.iter().map(|a| a.1[i]).max().unwrap();
                    ((values[i] * 12 + best / 2) / best) as usize
                })
                .collect();
            let shown: Vec<usize> = parse(text(n))
                .iter()
                .flatten()
                .flatten()
                .filter_map(|p| match p.style {
                    Style::Picture(i) => super::super::markup::rating(i),
                    _ => None,
                })
                .collect();
            assert_eq!(shown, want, "topic {n}");
        }
    }

    #[test]
    fn every_page_is_reached_from_the_contents() {
        let mut seen = std::collections::BTreeSet::from([0]);
        let mut next = vec![0];
        while let Some(n) = next.pop() {
            for p in parse(text(n)).iter().flatten().flatten() {
                if let Style::Link { topic, .. } = p.style
                    && seen.insert(topic)
                {
                    next.push(topic);
                }
            }
        }
        for n in (0..77).filter(|&n| n != super::super::topics::NOT_DISCOVERED) {
            assert!(seen.contains(&n), "topic {n}");
        }
    }
}
