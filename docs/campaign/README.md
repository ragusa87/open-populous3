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
  whether the player went to its pyramids does not matter. Level 8 is the one exception (below).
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
- 8 to 10 levels, all playable with `--no-original`; our own scenarios, no remake of the original's.
- A tutorial, about one new spell or building a level, then a few special ones where the shaman is alone or the village in danger.
- The order is `assets/levels/campaign.txt`: a level opens once the one before is won.

- How a level goes, from the second on: the enemy casts the new spell early, seen but not crippling; the player holds out
  with what they have; the shaman reaches the pyramid; they win with the spell and keep it in the levels after.
- Until the pyramid is reached the player is a spell behind, so another advantage makes up for it. In level 2 it is the land: more
  wood and more room to grow the village than the enemy has (decided with the user, 2026-12-29). The later levels have
  one such advantage each, not always the land.
- Nothing the player does carries over from one level to the next: each level's files set the spells known at its start, the player's
  and each computer tribe's apart (`Made::script`). So the story does not branch.
- The original has a sinking island and spells found in pyramids too: maps and events must be clearly ours.

## Levels
Stages: idea, designed (the user agreed to its page), made, tested (the user played it), done.

| Order | Level | New in it | Goal | Stage |
|---|---|---|---|---|
| - | `two-shores` | - | bridge a strait, defeat a village | made, to try the whole chain; its place in the campaign is not decided |

The campaign's levels: the list is agreed, none has its page yet (names and folders to choose). "Spell" is the one the enemy has first
and the level's pyramid teaches.

| Order | Enemy | Spell | How the player suffers it | Goal | Stage |
|---|---|---|---|---|---|
| 1 | none | - (Convert, from a pyramid) | she wakes with no memory among wild people | build a tribe | idea |
| 2 | Red | Blast | braves thrown into the sea | take the village | idea |
| 3 | Green | Land Bridge | her bridge to an island that seemed safe stays, and she attacks over it again and again | bridge to a totem, pray there: an Angel of Death falls on her and the level is won | idea |
| 4 | Yellow | Swarm | the player's preachers scatter in mid-sermon while hers convert | silence her preachers, clear her towers, take the village | idea |
| 5 | Red | Lightning | whole groups struck dead, towers set on fire | hold with the totems' shields, then break the defences | idea |
| 6 | Yellow | Hypnotism | the player's own warriors turn on them | defeat her, a memory comes back | idea |
| 7 | Green; Yellow, who stays put | Erosion | the coast crumbles, homes included | take Yellow's island, wash down Green's ridge, burn her village | idea |
| 8 | Red and Green, rivals; Yellow an ally | none new | the malediction strikes back: no spell left, for anybody | win five spells back, defeat both | idea |
| 9 | Red, Yellow and Green | Volcano | a volcano rises in the village | defeat all three | idea |

What the pyramids teach (agreed). The building's is easy and near home, the spell's hard and further away.

| Order | Easy pyramid | Hard pyramid |
|---|---|---|
| 1 | Convert | - |
| 2 | warrior training | Blast |
| 3 | drum tower | Land Bridge |
| 4 | temple | Swarm |
| 5 | - (the shield totems instead) | Lightning |
| 6 | spy training | Hypnotism |
| 7 | boat house, firewarrior training | Erosion |
| 8 | - | five lost spells, one each: Convert, Blast, Swarm, Lightning, Land Bridge |
| 9 | - | Volcano |

Huts are known from the start of level 1.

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
- The player's side: a wide, flat valley, several groves, most of the wild people. Room for about three times Red's huts.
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
Decided with the user (2026-12-29): totems give Magical Shield, to help against Lightning.

Proposed:
- Rules used (spells.md, Magical Shield and Lightning): a shield covers the 6 nearest followers for 120 seconds, against Lightning, Blast and a
  firewarrior's bolt; not against blows, not the shaman, not buildings. Lightning kills up to 7 people in one cell and sets a building on fire.
- So the shield is this level's advantage while the spell is missing: a shielded group of 6 crosses the ground Red strikes, the shaman
  behind it; towers and huts are still lost.
- Each prayer gives one charge (a `Once` discovery), and a totem gives again after a longer prayer. Two totems: one by the player's village,
  safe; one on the way to the pyramid, in reach of Red.
- The pyramid is past a stretch of open ground under Red's Lightning.
- Once Lightning is learnt it is used on Red's towers and on her shaman, who has no shield.
- Red strikes at a steady, slow rhythm set by her script, so that a player can count on the time between two.

### Level 6, so far
Decided with the user (2026-12-29):
- Two pyramids: spy training in ruins just outside the player's village, and Hypnotism at the edge of Yellow's, behind one or two towers.

Proposed:
- Rules used (spells.md, Hypnotism): the 6 nearest people of other tribes change sides for about 37 seconds, then come back; not a shaman, not the shielded.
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
Decided with the user (2026-12-29):
- Two enemies, Red and Green, who hunt the player. At the start nobody can cast anything.
- Every building and unit learnt before is known, but no spell. Five are won back, each in its own pyramid. All are known again in level 9.
- An alliance is played here, as a hint of the end: Yellow is the player's ally.
- The user agreed to what follows, up to the alliance's details (2026-12-29).
- The five: Convert, Blast, Swarm, Lightning, Land Bridge. Hypnotism and Erosion only come back in level 9.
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

### Level 9, so far
Decided with the user (2026-12-29):
- Won by defeating all three tribes.
- When a tribe is defeated, a totem appears where its reincarnation circle was, with a great gift: Angel of Death from Red's, Volcano from
  Green's, Firestorm from Yellow's.
- Yellow, the ally of level 8, is an enemy again.

Proposed:
- Rules used: a tribe is out once it has no living person, and its circle then sinks (outcome.md "Automatic elimination"); a "tribe gone"
  trigger can wake a totem that was hidden until then (level-format.md "Triggers in the game").
- One charge each. As the gift depends on the tribe, the order in which the player defeats them is a choice. The last one's comes too late to be used, as the level is won.
- The computer tribes never pray at these totems.
- Red has Volcano first and raises one near the player's village; its pyramid is in the middle of the map, between the four.
- The alliance is told at the end, not played: the level is won once all three are out, and a tribe that is out cannot be an ally. No script
  command to change alliances is known here (ai-scripts.md); they are set in a level's header.
- The totem in a beaten tribe's circle is the first sign of it: not loot but a gift, a short message from her shaman saying so.
- The closing text: the three are reborn, none attacks, each gives the memory she kept, and the player's gives hers, the malediction.
- The three are not allies during the level: each wants to be the one that is whole.
- The last memory, as Volcano is learnt: the player cast it on everybody, and the malediction was her own.

To check before designing them:
- Level 1: messages come from a computer tribe's script, and it has no enemy.
- Level 3: that attacks do cross a bridge raised during the level (a script can ask with `NAV_CHECK`), and that Green does not pray at the totem.
- Level 7: that the ridge does stop the aim, that Erosion lowers it enough, and that Land Bridge cannot cross to the island.
- Level 9: that a hidden totem can stand on a tribe's circle, and rises once the circle has sunk.
- The end: where a closing text can show; the win dialog has only its headline and reason (outcome.md).
- Level 8: how a computer ally behaves beside the player (its attacks, its preachers, its defence).
