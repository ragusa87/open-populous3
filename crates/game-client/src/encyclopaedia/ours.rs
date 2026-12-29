//! Our own words for the Encyclopaedia, for a game without the original's texts: written here from how our game
//! plays, with the original's topic numbers and markup (`markup`).

/// Our text for topic `n`; the "nothing yet" page for one we have no words for.
pub fn text(n: usize) -> &'static str {
    match n {
        0 => {
            "<t>Contents</t><a 1>First steps</a><r><a 2>The land</a><r><a 12>Buildings</a><r><a 22>Spells</a><r>\
             <a 39>Followers</a><r><a 46>Orders</a><r><a 63>The panel</a>"
        }
        1 => {
            "<t>First steps</t>You lead a tribe through its <a 40>shaman</a>. Raise <a 13>huts</a> so that your \
             <a 41>braves</a> grow in number, train some of them to fight, and let their <a 75>mana</a> charge \
             your <a 22>spells</a>.<r><r>A rival tribe is beaten once none of its people is left.<r><r>Pick a green \
             word to read on. Pointing at something in the game and pressing F1 opens its page."
        }
        2 => {
            "<t>The land</t>The world is round: walk far enough and you are back where you started.<r><r>\
             <a 3>Trees and wood</a><r><a 4>Water</a><r><a 5>The reincarnation site</a><r><a 6>Stone heads</a><r>\
             <a 7>Vaults of knowledge</a><r><a 8>Totem poles</a><r><a 9>Wildmen</a><r><a 10>Boats</a><r>\
             <a 11>Balloons</a><r><a 75>Mana</a>"
        }
        3 => {
            "<t>Trees and wood</t>Every building is made of wood. Braves cut it from trees, a piece at a time: a \
             tree shrinks with each piece and slowly grows back, unless it is cut down to nothing or burnt.<r><r>\
             Wood left on the ground can be <a 53>picked up</a> by anyone's braves."
        }
        4 => {
            "<t>Water</t>People drown in it. They cross it in a <a 10>boat</a>, over it in a <a 11>balloon</a>, or \
             on dry feet once a <a 28>land bridge</a> is raised.<r><r>Ground sinking under the sea takes with it \
             the buildings that stood there."
        }
        5 => {
            "<t>The reincarnation site</t>The ring of stones where your <a 40>shaman</a> comes back a while after \
             she dies, as long as some of your people live.<r><r>Nobody can build on it. Where it has been taken \
             away, her death is final."
        }
        6 => {
            "<t>Stone heads</t>Send people to <a 58>worship</a> a stone head: with enough of them praying long \
             enough it answers with its gift, often a few casts of a spell. Some answer again after a rest."
        }
        7 => {
            "<t>Vaults of knowledge</t>A <a 40>shaman</a> praying before a vault learns what it keeps, a spell or \
             the plans of a building. Only she can do it, and only once."
        }
        8 => {
            "<t>Totem poles</t>People <a 58>worshipping</a> at a totem pole set something off in the level: the \
             land may rise, or a prison open. The more pray, the faster it goes."
        }
        9 => {
            "<t>Wildmen</t>They belong to no tribe and wander about, eating and drinking. A <a 40>shaman</a> makes \
             <a 41>braves</a> of them with <a 24>Convert</a>. Be there before the others."
        }
        10 => {
            "<t>Boats</t>Built in a <a 19>boat house</a> from the wood its crew brings. A boat carries five people \
             over water, and those aboard can fight from it if they strike from afar.<r><r>Select people and click \
             the boat to get in; click the shore to land."
        }
        11 => {
            "<t>Balloons</t>Built in a <a 20>balloon hut</a>. A balloon carries two people over land and sea alike, \
             out of reach of anyone who fights by hand. <a 43>Firewarriors</a> can shoot from it, and be shot down."
        }
        12 => {
            "<t>Buildings</t>Choose one on the <a 71>buildings page</a>, turn it with Space, place it: \
             <a 41>braves</a> near by do the rest.<r><r><a 13>Hut</a><r><a 14>Guard tower</a><r>\
             <a 15>Warrior hut</a><r><a 16>Temple</a><r><a 17>Spy hut</a><r><a 18>Firewarrior hut</a><r>\
             <a 19>Boat house</a><r><a 20>Balloon hut</a><r><a 21>Guard post</a>"
        }
        13 => {
            "<t>Hut</t>New <a 41>braves</a> are born here, the faster the more people live in it. A lived-in hut \
             grows twice when there is wood around, and then houses more.<r><r>The number of huts bounds how big \
             your tribe can get."
        }
        14 => {
            "<t>Guard tower</t>Whoever stands up there sees far and hits from further away: a good place for a \
             <a 40>shaman</a>, a <a 43>firewarrior</a> or a <a 44>preacher</a>. It warns you of enemies coming near, \
             and huts can be built further out around it."
        }
        15 => {
            "<t>Warrior hut</t>Turns <a 41>braves</a> into <a 42>warriors</a>, one after the other. Training takes \
             <a 75>mana</a>: the bar on the building shows how much has come in."
        }
        16 => {
            "<t>Temple</t>Turns <a 41>braves</a> into <a 44>preachers</a>, one after the other, for <a 75>mana</a>."
        }
        17 => {
            "<t>Spy hut</t>Turns <a 41>braves</a> into <a 45>spies</a>, one after the other, for <a 75>mana</a>."
        }
        18 => {
            "<t>Firewarrior hut</t>Turns <a 41>braves</a> into <a 43>firewarriors</a>, one after the other, for \
             <a 75>mana</a>."
        }
        19 => {
            "<t>Boat house</t>Stands by the shore. The <a 41>braves</a> sent to work in it fetch wood and build \
             <a 10>boats</a>, until all its moorings are taken."
        }
        20 => {
            "<t>Balloon hut</t>The <a 41>braves</a> sent to work in it fetch wood and build <a 11>balloons</a>, \
             until there is no room left for another."
        }
        21 => {
            "<t>Guard post</t>A fire people gather round. Those posted there stand in a circle, go after enemies who \
             come near, and come back. It costs no wood."
        }
        22 => {
            "<t>Spells</t>Cast by your <a 40>shaman</a>, who must be near enough. <a 75>Mana</a> charges them one \
             after the other, up to a few casts of each.<r><r><a 23>Blast</a><r><a 24>Convert</a><r>\
             <a 25>Ghost Army</a><r><a 26>Swarm</a><r><a 27>Invisibility</a><r><a 59>Magical Shield</a><r>\
             <a 28>Land Bridge</a><r><a 29>Lightning</a><r><a 30>Hypnotism</a><r><a 31>Whirlwind</a><r>\
             <a 32>Swamp</a><r><a 33>Flatten</a><r><a 34>Earthquake</a><r><a 35>Erosion</a><r><a 36>Firestorm</a><r>\
             <a 37>Angel of Death</a><r><a 38>Volcano</a><r><a 62>Armageddon</a><r><a 60>Teleport</a><r>\
             <a 61>Bloodlust</a>"
        }
        23 => {
            "<t>Blast</t>A ball of fire that throws people through the air. Cheap and quick, and deadly near a cliff \
             or the sea."
        }
        24 => {
            "<t>Convert</t>Makes <a 41>braves</a> of the <a 9>wildmen</a> around the place it is cast on."
        }
        25 => {
            "<t>Ghost Army</t>Copies of one of your people, running at the enemy. They hurt nobody and vanish at the \
             first blow, but who is to know?"
        }
        26 => {
            "<t>Swarm</t>Insects that chase enemies about. Whoever they sting panics, drops everything and runs, and \
             suffers a little."
        }
        27 => {
            "<t>Invisibility</t>A few of your people are not seen by the other tribes for a while. Striking someone \
             ends it."
        }
        28 => {
            "<t>Land Bridge</t>Raises the ground between your <a 40>shaman</a> and the place you choose, over sea or dip."
        }
        29 => {
            "<t>Lightning</t>Falls on one spot. Whoever it hits dies, a <a 40>shaman</a> too; it breaks buildings and \
             sets trees on fire."
        }
        30 => {
            "<t>Hypnotism</t>Enemies near by fight for you for a while, then go back to their own side. It does \
             nothing to a <a 40>shaman</a>."
        }
        31 => {
            "<t>Whirlwind</t>A wandering funnel that tears buildings apart piece by piece, carries people up and \
             lets them fall."
        }
        32 => {
            "<t>Swamp</t>Poisoned ground: the first people to step in it die, whichever tribe they are from. It \
             fades with time, and with each life it takes."
        }
        33 => {
            "<t>Flatten</t>Levels the ground around the place you point at to that height. Good for building, and for climbing."
        }
        34 => {
            "<t>Earthquake</t>Splits the ground along a line. Buildings on it crack, and lava runs from the opening \
             and burns those it reaches."
        }
        35 => "<t>Erosion</t>Wears the land away, down to under the sea, with what stands on it.",
        36 => {
            "<t>Firestorm</t>Balls of fire rain over a wide place, on people and buildings alike."
        }
        37 => {
            "<t>Angel of Death</t>A winged creature that hunts enemies down one by one. She does not last for ever, \
             and <a 43>firewarriors</a> can bring her down sooner."
        }
        38 => {
            "<t>Volcano</t>The ground rises into a mountain that spits fire and lava. What stood there is gone; the \
             mountain stays."
        }
        39 => {
            "<t>Followers</t><a 40>Shaman</a><r><a 41>Brave</a><r><a 42>Warrior</a><r><a 43>Firewarrior</a><r>\
             <a 44>Preacher</a><r><a 45>Spy</a><r><r>Everyone brings <a 75>mana</a>, more of it when busy."
        }
        40 => {
            "<t>Shaman</t>Your leader, and the only one who casts <a 22>spells</a>. When she dies she comes back at \
             her <a 5>reincarnation site</a>.<r><r>\
             <i 20> Life<r><i 10> Blows<r><i 19> Speed"
        }
        41 => {
            "<t>Brave</t>Builds, fetches wood, crews the boat and balloon huts, and trains into any of the others. \
             Can fight when it must, poorly.<r><r>\
             <i 14> Life<r><i 10> Blows<r><i 19> Speed"
        }
        42 => {
            "<t>Warrior</t>The best in a hand-to-hand fight, and the one to send against buildings. Trained in the <a 15>warrior hut</a>.<r><r>\
             <i 19> Life<r><i 20> Blows<r><i 17> Speed"
        }
        43 => {
            "<t>Firewarrior</t>Throws fire from afar, at people, <a 11>balloons</a> and the <a 37>Angel of Death</a>. \
             Weak when it comes to blows. Trained in the <a 18>firewarrior hut</a>.<r><r>\
             <i 12> Life<r><i 10> Blows<r><i 18> Speed"
        }
        44 => {
            "<t>Preacher</t>Enemies near by sit down to listen, and after a while join you. Another preacher does \
             not listen: the two fight. Trained in the <a 16>temple</a>.<r><r>\
             <i 15> Life<r><i 10> Blows<r><i 17> Speed"
        }
        45 => {
            "<t>Spy</t>Takes the colours of another tribe and walks among its people, and sets fire to its \
             buildings. Guard towers and spies see through it. Trained in the <a 17>spy hut</a>.<r><r>\
             <i 12> Life<r><i 10> Blows<r><i 20> Speed"
        }
        46 => {
            "<t>Orders</t>Click people to select them, or drag a box round them, then click where they should go or \
             what they should act on. Hold Ctrl to chain several orders.<r><r><a 47>Walk</a><r>\
             <a 48>Attack an enemy</a><r><a 49>Attack a building</a><r><a 50>Build</a><r><a 51>Enter a building</a><r>\
             <a 52>Cut wood</a><r><a 53>Pick wood up</a><r><a 54>Guard</a><r><a 55>Board a boat</a><r>\
             <a 56>Board a balloon</a><r><a 57>Sabotage</a><r><a 58>Worship</a>"
        }
        47 => {
            "<t>Walk</t>Click the ground: the selected people go there and stand about it. With Ctrl and Alt held, \
             the points you click become a round they patrol."
        }
        48 => {
            "<t>Attack an enemy</t>Click someone of another tribe. People also defend themselves, and help those fighting near them."
        }
        49 => {
            "<t>Attack a building</t>Click another tribe's building: they break in, fight those inside, and pull it \
             down."
        }
        50 => {
            "<t>Build</t>Place a plan from the <a 71>buildings page</a>, or send <a 41>braves</a> to one already \
             placed. They level the ground, then bring wood until it is done."
        }
        51 => {
            "<t>Enter a building</t>Click one of your buildings to send people in: to live in a <a 13>hut</a>, to be \
             trained, to stand guard on a tower. Shift and click lets one out."
        }
        52 => {
            "<t>Cut wood</t>Click a <a 3>tree</a>: <a 41>braves</a> cut a piece each and bring it where it is needed."
        }
        53 => "<t>Pick wood up</t>Click wood lying on the ground.",
        54 => {
            "<t>Guard</t>Press G and the selected people stay by your <a 40>shaman</a>, wherever she goes; G again \
             ends it. To hold a place instead, light a <a 21>guard post</a>."
        }
        55 => {
            "<t>Board a boat</t>Click a <a 10>boat</a> with people selected. Shift and click lets one off."
        }
        56 => {
            "<t>Board a balloon</t>Click a <a 11>balloon</a> with people selected. Shift and click lets one off."
        }
        57 => {
            "<t>Sabotage</t>Send <a 45>spies</a> against a building of another tribe: they slip up to it and set it \
             on fire."
        }
        58 => {
            "<t>Worship</t>Click a <a 6>stone head</a>, a <a 8>totem pole</a> or a <a 7>vault</a>: people kneel \
             before it. They stay until it answers, or until you call them away."
        }
        59 => {
            "<t>Magical Shield</t>Protects a few of your people from harm, magic most of all, for a while."
        }
        60 => "<t>Teleport</t>Moves your <a 40>shaman</a> at once to where you point.",
        61 => "<t>Bloodlust</t>Those it touches fight harder for a while.",
        62 => {
            "<t>Armageddon</t>Every building falls, and all the tribes are brought to one place to settle it. The \
             last standing wins."
        }
        63 => {
            "<t>The panel</t><a 64>Map</a><r><a 65>Fights</a><r><a 66>Who takes orders</a><r>\
             <a 67>The shaman's picture</a><r><a 68>The question mark</a><r><a 69>The other tribes</a><r>\
             <a 70>Your people</a><r><a 71>Buildings page</a><r><a 72>Spells page</a><r><a 73>Followers page</a><r>\
             <a 75>Mana</a><r><a 76>How fast spells charge</a>"
        }
        64 => {
            "<t>Map</t>Shows the land you have seen, its buildings and people in their tribe's colour. Click it to \
             go there. Enter shows the whole world."
        }
        65 => {
            "<t>Fights</t>When your people are attacked a sign appears. Space, or a click on it, takes you there."
        }
        66 => {
            "<t>Who takes orders</t>Tells whether a click picks people of its own accord for the order you give."
        }
        67 => {
            "<t>The shaman's picture</t>Click it to select her, right-click to go to where she is. The bar beside it \
             is her health."
        }
        68 => {
            "<t>The question mark</t>Click it, then anything on the panel, to read about it here."
        }
        69 => {
            "<t>The other tribes</t>One button per rival still alive. With <a 45>spies</a> selected, click it for its colours."
        }
        70 => {
            "<t>Your people</t>How many you have, and how many there is room for in your <a 13>huts</a>."
        }
        71 => {
            "<t>Buildings page</t>The plans you know. A question mark is one to find, often in a <a 7>vault</a>."
        }
        72 => {
            "<t>Spells page</t>Your <a 22>spells</a>, with the casts ready. Right-click one to stop or resume its \
             charging, so that the others go faster."
        }
        73 => {
            "<t>Followers page</t>What your people are doing, kind by kind. Click a number to select them."
        }
        74 => {
            "<t>Not known yet</t>Your tribe has not discovered this so far. Look for a <a 7>vault</a> or a <a 6>stone head</a>."
        }
        75 => {
            "<t>Mana</t>Your people's faith, the more the merrier: those at work bring more than idle ones, and a \
             praying crowd the most. It charges <a 22>spells</a> and trains specialists."
        }
        76 => {
            "<t>How fast spells charge</t>The bar shows the <a 75>mana</a> coming in. It fills as your tribe grows."
        }
        77..=87 => {
            "<t>Shaping the land</t>These tools belong to levels where you shape the land before play starts."
        }
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::super::markup::{Style, parse};
    use super::super::topics::COUNT;
    use super::*;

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
