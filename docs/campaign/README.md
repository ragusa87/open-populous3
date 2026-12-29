# Our campaign: design

What was decided for our own levels, and why. The levels' files are made from these pages, never the other way round;
how to make one is in the `make-level` skill (`.claude/skills/make-level/SKILL.md`). One page per level beside this one, from
[template.md](template.md), named after its folder in `assets/levels/`.

## Story
Decided with the user (2026-12-29):
- A malediction split a great spirit's memory between four shamans, one in each tribe. All four want the same thing: to
  gather the memory so that the spirit is whole again. None is evil; each believes that only one can end up whole.
- The player's shaman died and comes back remembering nothing: she learns everything again from the start.
- In each level the enemy knows one spell more than the player and uses it on them. The player holds out, discovers it, and fights
  back with it. Otherwise the tribes have more or less the same spells, so that the game is balanced.
- A spell is discovered in a **pyramid of knowledge** (worship.md "Pyramids of knowledge (vaults)"): the shaman alone prays at
  its door, goes in and keeps the spell for good.
- No tribe is ever gone for good: a shaman defeated in one level is back in a later one. The number of enemies varies between levels.
- A level starts with everything the levels before it teach already known, so only what is new has a pyramid. Winning a level is enough:
  whether the player went to its pyramids does not matter. Level 11 is the one exception (below).
- The end: the four become allies and share their memories, and so are one spirit again.
- Every new spell and every new building has its own pyramid, and only the shaman uses them.

The rest of the story, agreed too:
- Why being hit teaches: the four are one spirit, so suffering a spell wakes the memory of having cast it. The pyramid is where
  that memory is taken back.
- What each remembers: Red the wars, Yellow the people, Green the land, Blue (the player) nothing. Blue's blank is the memory of the
  malediction itself. Defeating a shaman gives back a piece of what she remembers, not her
  whole share: she is reborn, as the player's was, and that is part of the malediction.
- Who cast it: the spirit, on herself, to forget that she ended a war by destroying everyone, her own people included. The wild
  people descend from the few who survived.
- They were wrong all along: taking a memory by force only brings back a piece of it, and the war starts again with each rebirth. Only
  shared does it come back whole, the guilt too, which four can carry.

## For every level
- 12 levels, all playable with `--no-original`; our own scenarios, no remake of the original's.
- A tutorial, about one new spell or building a level, then a few special ones where the shaman is alone or the village in danger.
- The order is `assets/levels/campaign.txt`: a level opens once the one before is won.

- How a level goes, from the second on: the enemy casts the new spell early, seen but not crippling; the player holds out
  with what they have; the shaman reaches the pyramid; they win with the spell and keep it in the levels after.
- Until the pyramid is reached the player is a spell behind, so another advantage makes up for it. In level 2 it is the land: more
  wood and more room to grow the village than the enemy has (decided with the user, 2026-12-29). The later levels have
  one such advantage each, not always the land.
- Nothing the player does carries over from one level to the next: each level's files set the spells known at its start, the player's
  and each computer tribe's apart (`Made::script`). So the story does not branch.
- Nothing in the game keeps a computer tribe from praying at a totem, but it only does so when its script says it (`PRAY_AT_HEAD`): we never
  script it (decided with the user, 2026-12-29). A totem needs a real prayer (`PrayTime` above 0): at 0 anyone standing there sets it off.
- Several ways to win a level are fine: what was learnt before may offer another way than the level's new spell or building (decided with the
  user, 2026-12-29).
- The original has a sinking island and spells found in pyramids too: maps and events must be clearly ours.

## The land
Wanted by the user (2026-12-29): land that looks real, with variations in height, curves and hills; familiar, not generated.
Proposed, to discuss:
- The land tells a story before it is shaped: one sentence a level, such as "a ridge that broke in two and let the sea in". Then the large
  shapes by hand, the small ones by the tools.
- Coasts are drawn, never round: bays, a headland, a spit; a beach on the gentle side, a cliff on the steep one.
- Hills come in chains with a bent crest and saddles, one side steeper than the other. No cone alone on a plain.
- Valleys run from the heights to the sea, widening, and are the natural ways: a path curves round a hill rather than through it.
- Plains roll a little. Ground for a village is eased into the land around it, with an uneven edge, never a flat square.
- One place to remember in each level (a split rock, a hooked bay, twin hills), used in its messages and its fights.
- Trees follow the land: thick in valleys and on the sheltered side, thin on crests, none on the beach. No even spacing.
- The land serves the play first: where people must walk and build is checked, not only looked at.

The tools to make it, the same for every level: [level-format.md](../specs/level-format.md) "Shaping the land".

## How the enemies attack
Agreed with the user (2026-12-29). How the commands behave: ai-scripts.md "Attacks and spells".
- A computer tribe builds, trains and defends by itself, but never decides to attack: every attack is a line of its script (`ATTACK`). So we
  choose each one: when, how many, which kinds, at what, and when they turn back.
- Three ways to start one:
  - the clock: a turn is reached (12 turns a second). Sure to come, but the same in every game;
  - strength: the tribe has enough people of its own. A player who weakens it has more peace;
  - an event: the player did something the script can see (people near a marker, a pyramid used, a building or a number of people reached).
- Rule: an attack waits for a first peace, then for strength, with the clock only as a limit so that a level never stays still. Events are for
  the story's moments: the first use of the new spell, Green's last attack during the prayer in 3.
- Between two attacks, a pause to rebuild; after a lost one, a longer pause. Each attack a little larger than the one before, up to a maximum.
- Attacks do not wipe out: each has a score to withdraw at (`damage`), low in the first levels, 999 (to the death) only for a last attack.
- Before an attack: `NAV_CHECK`, so that nobody leaves without a way; by boat or balloon, vehicles ready, or the attack is dropped.
- A force sets off with whoever is free, fewer than asked if need be: the script tests its own numbers first.
- A warning, a message from the shaman, when the first attack of a level leaves; none for the later ones.
- Numbers (peace, sizes, pauses) come from the statistics of the original's levels ([level-design.md](../specs/level-design.md)), then from the
  user's play. The numbers given for a level below are first guesses until then.
- What was taken from those statistics (2026-12-29): about 25 wild people a tribe from level 2 on; the first attack of levels 2 to 5 waits for
  a player worth attacking (his people or warriors), the clock being only the soonest and the latest; later enemies set off once they have
  the fighters to send and a few more to keep at home; 12 people at most in an attack; towns of about 10 buildings in levels 10 to 12.
- What was not: the player keeps a village at the start (the original's has almost nothing), and the late enemies have less than half the huts they
  would have there. With as many huts each grows to 70 people and the simulated player does not finish.

## Levels
Stages: idea, designed (the user agreed to its page), made, tested (the user played it), done.

| Order | Level | New in it | Goal | Stage |
|---|---|---|---|---|
| - | `two-shores` | - | bridge a strait, defeat a village | made, to try the whole chain; its place in the campaign is not decided |

The campaign's levels: the list is agreed; all are made (2026-12-29), none played by the user yet. Names and folders are ours to change. "Spell" is the one the enemy has first
and the level's pyramid teaches.

| Order | Level | Enemy | Spell | How the player suffers it | Goal | Stage |
|---|---|---|---|---|---|---|
| 1 | [first-fires](first-fires.md) | none | - (Convert, from a pyramid) | she wakes with no memory among wild people | build a tribe | made |
| 2 | [the-shelf](the-shelf.md) | Red | Blast | braves thrown into the sea | take the village | made |
| 3 | [four-shores](four-shores.md) | Green | Land Bridge | her bridge to an island that seemed safe stays, and she attacks over it again and again | bridge to a totem, pray there: an Angel of Death falls on her and the level is won | made |
| 4 | [the-listeners](the-listeners.md) | Yellow | Swarm | the player's preachers scatter in mid-sermon while hers convert | silence her preachers, clear her towers, take the village | made |
| 5 | [burning-ground](burning-ground.md) | Red | Lightning | whole groups struck dead, towers set on fire | hold with the totems' shields, then break the defences | made |
| 6 | [borrowed-faces](borrowed-faces.md) | Yellow | Hypnotism | the player's own warriors turn on them | defeat her, a memory comes back | made |
| 7 | [the-pass-and-the-sea](the-pass-and-the-sea.md) | Green; Yellow, who stays put | Erosion | the coast crumbles, homes included | take Yellow's island, wash down Green's ridge, burn her village | made |
| 8 | [high-islands](high-islands.md) | Red | Whirlwind | people carried off, wood torn out of the buildings | fly to her plateau, defeat her | made |
| 9 | [three-paths](three-paths.md) | Green | Swamp | the few safe paths close | cross the marsh, defeat her | made |
| 10 | [between-two-fires](between-two-fires.md) | Red and Green, at war | Firestorm (Red), Earthquake (Green) | caught between two bigger tribes | defeat both | made |
| 11 | [empty-hands](empty-hands.md) | Red and Green, rivals; Yellow an ally | none new | the malediction strikes back: no spell left, for anybody | win five spells back, defeat both | made |
| 12 | [the-middle-of-the-world](the-middle-of-the-world.md) | Red, Yellow and Green | Volcano | a volcano rises in the village | defeat all three | made |

What the pyramids teach (agreed). The building's is easy and near home, the spell's hard and further away.

| Order | Easy pyramid | Hard pyramid |
|---|---|---|
| 1 | Convert | - |
| 2 | warrior training | Blast |
| 3 | drum tower | Land Bridge |
| 4 | temple | Swarm |
| 5 | Flatten (Magical Shield from its totems, known after the level) | Lightning |
| 6 | spy training | Hypnotism |
| 7 | boat house, firewarrior training | Erosion |
| 8 | balloon workshop | Whirlwind |
| 9 | Invisibility | Swamp |
| 10 | - | Firestorm, Earthquake |
| 11 | - | five lost spells, one each: Convert, Blast, Swarm, Lightning, Land Bridge |
| 12 | - | Volcano |

Huts are known from the start of level 1.

The sections below are the design each level was made from; what was made, and where it differs, is in the level's page.

### Level 1, so far
Decided with the user (2026-12-29): the level explains that one builds only near the reincarnation circle or near another building of
one's own. It is won at 30 people. Its messages are short, spoken by the shaman herself.

Proposed:
- Rules used (`game_core::placement`): a plan needs the circle or a finished building of the tribe about 3 cells away; a drum tower may stand
  anywhere, which is what level 3's easy pyramid teaches. A refused place already says "Too far from your buildings".
- She wakes in the circle, alone, with no spell. The one pyramid in sight teaches Convert, without danger; then she calls the wild people.
- The land teaches the rule: flat ground by the circle for two or three huts only, then a valley with the wood and more wild people. To get
  there the village grows hut by hut, each one opening the ground for the next.
- Messages: once the first people follow her, that the circle is where a village starts; once the first hut stands, that the next can be
  built near it, further out.
- 30 people are more than the ground by the circle can house, so the rule has to be understood to win.

### Level 2, so far
Decided: the player has more wood and more room to build than Red, since she has Blast and they do not.

Proposed:
- The player's side: a wide, flat valley, several groves, half of the wild people. Room for about three times Red's huts.
- Red's side: a narrow shelf on a cliff over the sea, few trees, room for a handful of huts. Trees grow back (trees.md), so the
  lack of flat ground is what really limits her, and her script's `HOUSE_PERCENTAGE` keeps her village small.
- The danger is the edge: Blast throws people into the sea on her shelf and on the coast path, much less in the valley. The player learns to
  fight her inland, where numbers win.
- The pyramid stands between the two, nearer to the player, on open ground: the shaman needs warriors around her while she prays.
- Red comes early with a few warriors and one Blast, then leaves time to grow. She must be beatable by numbers alone, so that a player who
  misses the pyramid is slowed, not stuck.

### Level 3, so far
Decided with the user (2026-12-29):
- Green raises a bridge to the player's island. A bridge is permanent, so she attacks over it several times.
- The goal is to discover Land Bridge, and with it reach a totem.
- The pyramid is not at the player's home but elsewhere, reachable without Land Bridge, with a few enemies guarding it:
  at Green's outpost, at the far end of her bridge.
- The totem is a special one: praying there to the end sends an Angel of Death on Green and wins the level. The player casts nothing.
- Few kinds of units, as it is only the third level: braves, warriors and the shaman, for both tribes. No preacher, spy, firewarrior or
  vehicle. Each tribe's buildings are set to match: huts and warrior training (and the drum tower, from a pyramid, proposed).

Proposed:
- Four places: the player's island; Green's outpost with the pyramid, where her bridge starts; her village behind it, high and too
  strong to storm, joined to the outpost by a narrow neck of land; a small island with the totem, no way there but a bridge of the player's.
- So the bridge she attacks over is also the way to the pyramid: the player goes there between two attacks.
- The guards: 3 or 4 warriors standing by the pyramid, which Blast and a small group beat; they are not replaced at once.
- The player's advantage is that her bridge is the one way in: its end is a narrow place to hold, known from the first attack on.
- The bridge is raised by a trigger her script fires (`TRIGGER_THING`, a land bridge effect), not by her shaman's own cast.
- The totem casts the angel over Green's village itself (an Angel of Death effect as its trigger's target); the script sees that it has given
  (`GET_HEAD_TRIGGER_COUNT`), shows the village by a flyby, and wins (`TRIGGER_LEVEL_WON`) some 20 to 30 seconds later, not at once: the
  end of a level stops the fights, and the angel must be seen at work.
- A long prayer, during which Green sends her last and largest attack: the end is to protect the shaman, not to wait.
- Her village falls but she gets away: she is back in level 7.
- Attacks differ by their number of warriors only: about 3, then 5, then 8, the last one 12 (first guesses, to tune by playing). Green's shaman
  stays home, so that the player never meets a spell other than her bridge and Blast.
- Attacks grow slowly, with a pause after each, long enough to cross, beat the guards and pray.
- The original has a totem releasing angels of death too: this one's map, look and event must differ (one angel, no countdown, no race with
  the enemy, not the winged totem).

### Level 4, so far
Decided with the user (2026-12-29):
- Swarm is the tool against preaching, so both sides have preachers.
- It is also the tool against a drum tower with a firewarrior inside, so Yellow's village has some.
- The pyramid is in the middle of the map, guarded by preachers.
- The advantage: more wild people on the player's side, to replace those Yellow converts.

Proposed:
- Rules used (spells.md, Swarm): enemies it stings are hurt and panic, which breaks off a sermon; it raids an enemy building with people in
  it, throwing them out, up to three times. Shamans are immune.
- How it goes: Yellow's preachers come with a few warriors. The player answers with preachers of their own, learnt with the temple, and
  her Swarm scatters them. The pyramid follows, then two uses in turn: her preachers in the field, her towers at home.
- Her firewarriors only stand in towers, two or three on the way into her village, and do not come out to attack. The player cannot train any
  before level 7: as with the spells, a unit is met before it is owned.
- A way round the towers costs people but exists, so Swarm makes the village easier, not possible.

### Level 5, so far
Decided with the user (2026-12-29):
- Totems give Magical Shield, to help against Lightning.
- The land is lava. Small holes in the ground smoke: one not filled in time (Land Bridge, Flatten) sets off an Earthquake. After an original
  mechanic, now traced (rev/worship.md "Smoking ground, and what a script can do about it"); ours has its own map and rules.
- The holes are all there when the level is made; none opens later.
- What the original does when one goes off: an ordinary Volcano there (not an Earthquake), a message, the smoke gone, never again. Its
  Earthquakes come apart from the holes, again and again. Which of the two ours sets off is the user's to decide.
- A totem gives mana. It only appears once Flatten has been learnt in the level. It can be used without limit, but each prayer is long.

Proposed:
- Rules used (spells.md, Magical Shield and Lightning): a shield covers the 6 nearest followers for 120 seconds, against Lightning, Blast and a
  firewarrior's bolt; not against blows, not the shaman, not buildings. Lightning kills up to 7 people in one cell and sets a building on fire.
- So the shield is this level's advantage while the spell is missing: a shielded group of 6 crosses the ground Red strikes, the shaman
  behind it; towers and huts are still lost.
- Each prayer gives one charge (a `Once` discovery), and a totem gives again after a longer prayer. Two totems: one by the player's village,
  safe; one on the way to the pyramid, in reach of Red.
- The pyramid is past a stretch of open ground under Red's Lightning.
- Once Lightning is learnt it is used on Red's towers and on her shaman, who has no shield.
- Holes (a guess, see above): about eight, each leaving about 5 minutes, not all at once, a message as the first one is about to go off. One
  filled is quiet for good; one that went off never does it again, as in the original.
- So filling them all makes the land safe: the first ones near the village matter most, the far ones can wait. The mana totem is for that.
- A script reads the ground's height there (`GET_HEIGHT_AT_POS`) and fires the Earthquake (`TRIGGER_THING`); only the smoke has no way to be shown yet.
- The first hole is filled with Land Bridge, known since 3; then Flatten's easy pyramid.
- The mana totem is on the lava ground near a hole, its trigger without a limit (`NumOccurences` 0) and with a long `PrayTime`. It is hidden at first: the script sees that Flatten's pyramid has been used
  (`GET_HEAD_TRIGGER_COUNT` is 1 on a pyramid until then, 0 after) and fires the trigger that raises it. Its mana starts to flow about 80 seconds after the prayer.
- Red strikes at a steady, slow rhythm set by her script, so that a player can count on the time between two.

### Level 6, so far
Decided with the user (2026-12-29):
- Two pyramids: spy training in ruins just outside the player's village, and Hypnotism at the edge of Yellow's, behind one or two towers.

Proposed:
- Rules used (spells.md, Hypnotism): the 6 nearest people of other tribes change sides for about 37 seconds, then come back; not a shaman. In the original a shield does not help against it; ours
  spares the shielded until that is corrected ([spells.md](../todo/spells.md)).
- The advantage is one narrow way into the player's village: few can be turned at once, and Yellow's way in is known.
- A disguised spy sets a tower on fire and draws the defenders there; the shaman comes in with a few warriors, who hold them off while she prays.
- With Hypnotism the player turns Yellow's guards. Yellow is defeated here and a piece of her memory comes back: the people she loved. The ruins were theirs.

### Level 7, so far
Decided with the user (2026-12-29):
- Two enemies. One holds an island and never attacks first; the firewarrior training pyramid is there. The other, Green, is reached by land.
- The order: learn the boat house, cross with warriors, beat the island's people, learn firewarriors, then defeat Green.
- Three pyramids: boat house near home, firewarrior training on the island, Erosion.

Proposed:
- Rules used (combat.md "Firebolts"; spells.md, Erode): a firewarrior reaches 9 cells on low ground and up to 17 from the heights; a bolt takes
  200 from a brave but about half from a warrior, throws people back, and sets a building on fire; ground standing in the way stops the aim.
  A boat carries 5. Erosion washes ground down and hurts nobody itself.
- The island's people are Yellow's, back after 6: warriors and braves, and her shaman stays home. The sea is too wide for Land Bridge.
- Why firewarriors against Green: her village lies in a hollow behind a ridge, its one pass held by many warriors, too costly to storm with
  warriors alone. A height on the player's side looks down on it.
- The ridge stops the aim, so Erosion is the key: its pyramid is at the foot of the height, in front of the pass; once learnt, it washes the
  ridge down, and the firewarriors on the height reach the village and burn it. Her people must then come out and up to them.
- Firewarriors are weak against warriors, so the player keeps warriors in front of them.
- Green's own Erosion bites the player's coast now and then, never the inland ground, by triggers her script fires; it costs huts, not the
  level, and nothing at the very start. The advantage until then is that safe ground inland.
- Green is defeated here and a piece of her memory comes back: the land, and how it was destroyed.
- The original has a level where the computer erodes the player's island in the first minutes: ours must differ.

### Level 8, so far
Agreed with the user (2026-12-29):
- Red has Whirlwind. High islands in the sea: the player's two plateaus, joined by a narrow ridge; a small middle one; Red's.
- The islands are too far apart to be reached with Land Bridge. Boats, known since 7, are allowed: another way across, not
  a fault.
- The islands are high, which suggests the balloon. Each also has a beach, with a slope of land like a bridge from it up to the plateau: the way
  by boat.
- Few drum towers on the enemy's islands, or they would be too hard to reach.
- The easy pyramid, the balloon workshop, is on the player's second plateau. The hard one, Whirlwind, is on the middle island, guarded by two
  or three warriors.
- The level needs a lot of wood, as balloons are costly: about 40 trees on the player's side, most of them on the second plateau. In pieces
  (a full tree gives 4): the workshop 11, a balloon 3 for 2 people, a hut 3; so a workshop, 6 balloons and 5 huts rebuilt take 44.
- The advantage: two plateaus and that wood. A Whirlwind hits only one side, and the wood it tears out of buildings falls to the ground, to be
  used again (spells.md "Whirlwind").
- How it goes: Red's Whirlwind on the first plateau; rebuild and spread out; learn balloons; firewarriors shoot the guards from the air,
  where they reach further; the shaman flies over with one warrior and learns Whirlwind; it goes through Red's village before the landing.
- Red comes with a few balloons too, two people at a time, so the village needs guards. She has few trees.
- The memory: from the air the shaman sees the whole broken world, and knows places she has never been to in this life.

Details:
- The slope is walkable and about 4 cells wide. By boat: 5 people at a time, but one known way up. By balloon: 2 at a time, landing anywhere.
- Towers: none on the middle island; two at most on Red's, neither in reach of the beach and of the landing places at once. A firewarrior in
  a tower on a height reaches very far (combat.md "Firebolts"), which is why.
- Land Bridge reaches 10 cells, 15 from the greatest height and 20 from a drum tower there (`cast_range`), and a drum tower may stand
  anywhere: so at least 22 cells of sea between any two islands, with no islet in between.
- No shield here: by the original's code it holds against Whirlwind (rev/spell-effects.md "What Magical Shield stops"), still to be seen live
  ([spells.md](../todo/spells.md)).

### Level 9, so far
Agreed with the user (2026-12-29):
- Green has Swamp. A marsh lies between the two villages, with three safe paths. The advantage is Invisibility, and knowing the paths.
- Green casts Swamp on a path and closes it: whoever steps in dies, friend or enemy.
- The easy pyramid, near the village, teaches Invisibility; the hard one, deep in the marsh, Swamp.
- Her guards watch the last open path. Invisible warriors get past them and escort the shaman.
- With Swamp the player closes Green's paths in turn, so that her attacks stop, and attacks by the one left open.
- The memory: a drowned village of the first world lies under the marsh.

Details (spells.md, Invisibility and Swamp):
- Invisibility hides the 6 nearest followers for 2 minutes, never the shaman, and ends as soon as they fight.
- A swamp covers 3 x 3 cells and stays about 44 minutes, or until it has killed its number of people. So a path is 3 cells wide at most.

### Level 10, so far
Agreed with the user (2026-12-29):
- Red and Green are at war, the player small between them. Red has Firestorm, Green Earthquake: both are seen used between the two first.
- The old battlefield lies between the three villages, with two or three totems giving Bloodlust, one charge a prayer. It is the player's
  advantage, with two enemies who weaken each other. Red and Green do not pray there.
- Bloodlust: 6 fighters hit 3 times harder and take 8 times less from blows and bolts for 2 minutes, but nothing less from spells.
- Two hard pyramids: Firestorm near Red, Earthquake near Green. The player chooses which first, then uses the spell of one against the other.
- Waiting has a cost: one of the two ends up winning the war, and is then strong.
- Won by defeating both.
- The memory: the last day of the old war. She stood on this battlefield, and was the one who wanted it to end.

### Spells never learnt
Never a spell of the player's own: Bloodlust (totems of 10), Angel of Death (totems of 3 and 12), Ghost Army (a totem of 12). Armageddon is
never given: it is the spell that destroyed the first world, remembered at the very end and not cast.

### Level 11, so far
Decided with the user (2026-12-29):
- Two enemies, Red and Green, who hunt the player. At the start nobody can cast anything.
- Every building and unit learnt before is known, but no spell. Five are won back, each in its own pyramid. All are known again in level 12.
- An alliance is played here, as a hint of the end: Yellow is the player's ally.
- The user agreed to what follows, up to the alliance's details (2026-12-29).
- The five: Convert, Blast, Swarm, Lightning, Land Bridge. The others only come back in level 12.
- The player chooses the order. Only the shaman prays at a pyramid and goes in, as everywhere; but each
  is guarded so that one kind of unit is the best to clear her way, the people doing what magic did before:

| Pyramid | What stands in the shaman's way | Who clears it for her |
|---|---|---|
| Convert | nothing, close to home | nobody needed |
| Blast | a group of warriors | preachers |
| Swarm | preachers | firewarriors, from a distance |
| Lightning | drum towers | a spy setting them on fire |
| Land Bridge | the sea | a boat takes her there, with four others |

- Without Convert no wild people can be won over at first, so the player starts with a village and about 20 people.
- The advantage: Red and Green are not allies and fight each other too, so there are quiet times.
- They get a few spells back later, by the clock (`GIVE_PLAYER_SPELL`), so waiting has a cost.
- Won when both are defeated. Two or three spells can be enough: the five are a help, not a list to complete.
- Proposed for the alliance:
  - Set in the level's header, both ways, from the start (level-format.md "Allies"): Yellow and the player win together.
  - Why: in 7 she never attacked first; without magic she is as lost as the player, and comes to her rather than to Red or Green.
  - She has a small village on one side of the player's, with preachers and few warriors. She holds that side, and sends a few people against
    Red or Green now and then, by her script.
  - She can be lost without losing the level, but then Red and Green come from that side too.
  - One message, the first memory given and not taken: she tells the player a thing she remembers of her.

### Level 12, so far
Decided with the user (2026-12-29):
- Won by defeating all three tribes.
- When a tribe is defeated, a totem appears where its reincarnation circle was, with a great gift: Angel of Death from Red's, Volcano from
  Green's, Ghost Army from Yellow's.
- Yellow, the ally of level 11, is an enemy again.

Proposed:
- Rules used: a tribe is out once it has no living person, and its circle then sinks (outcome.md "Automatic elimination"); a "tribe gone"
  trigger can wake a totem that was hidden until then (level-format.md "Triggers in the game").
- One charge each. As the gift depends on the tribe, the order in which the player defeats them is a choice. The last one's comes too late to be used, as the level is won.
- Red has Volcano first and raises one near the player's village; its pyramid is in the middle of the map, between the four.
- The alliance is told at the end, not played: the level is won once all three are out, and a tribe that is out cannot be an ally. No script
  command to change alliances is known here (ai-scripts.md); they are set in a level's header.
- The totem in a beaten tribe's circle is the first sign of it: not loot but a gift, a short message from her shaman saying so.
- The closing text: the three are reborn, none attacks, each gives the memory she kept, and the player's gives hers, the malediction.
- The three are not allies during the level: each wants to be the one that is whole.
- The last memory: Armageddon, which the player cast on everybody, and the malediction, which was her own. She does not cast it again.

To check before designing them:
- Level 1: messages come from a computer tribe's script, and it has no enemy.
- Level 3: that attacks do cross a bridge raised during the level (a script can ask with `NAV_CHECK`).
- Level 5: how to show the smoke ([triggers.md](../todo/triggers.md)), and that an Earthquake there only costs the huts near it.
- Level 7: that the ridge does stop the aim, that Erosion lowers it enough, and that Land Bridge cannot cross to the island.
- Level 12: that a hidden totem can stand on a tribe's circle, and rises once the circle has sunk.
- The end: where a closing text can show; the win dialog has only its headline and reason (outcome.md).
- Level 10: that two computer tribes at war do weaken each other, and that neither wins too soon.
- Level 8: that Land Bridge cannot cross, cast from a balloon included; and that a computer tribe sends balloons.
- Level 11: how a computer ally behaves beside the player (its attacks, its preachers, its defence).
