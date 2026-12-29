# Our own campaign

**Status (2026-12-29):** the tools are there: levels from code, scripts from source, levels played in order, the skill and the
design pages (steps 1, 2, 5). The story, the 12 levels and the rules for attacks are agreed (step 4), in
[campaign/README.md](../campaign/README.md). All 12 are made
(2026-12-29, asked by the user in one go), a page each there. Next: the user plays them in order
([level-data.md](../todo/level-data.md) "Our own levels") and says what to change. Their numbers follow the statistics of the original's levels since 2026-12-29 (what was taken
and what was not: campaign/README.md). The two questions below were answered after the levels were made: levels 5, 6
and 8 still stand on guesses to compare with the answers.

The statistics of the original's levels are done: [level-design.md](../specs/level-design.md).

Answered by a spec session (2026-12-29):
- the smoking holes of a lava level (rev/worship.md "Smoking ground, and what a script can do about it"; the smoke is in the code and in level 5, which
  still shakes where the original erupts: the user's to decide);
- what Magical Shield protects from (rev/spell-effects.md "What Magical Shield stops"; in the code since): levels 5, 6 and 8. A live
  check of Hypnotism and Whirlwind is still open.

## Decided
- 12 levels (8 to 10 at first), playable with `--no-original`.
- Our own scenarios, not remakes of the original's.
- The basic idea: a tutorial, about one new spell or building per level, then a few special solo levels (a prison, a
  village that drowns, the shaman alone).
- An AI session makes the levels, the user tests them and asks for changes. No dedicated level tool or editor: a skill and
  design files in Markdown, committed ("How a level is made").

## Needs first
- Tools for land that looks real: done (level-format.md "Shaping the land").
- Where levels live, their texts, the menu: done (level-format.md "Making a level").
- Playing levels in order, one opening the next: done (level-format.md "Making a level").

## How a level is made
The design files hold what was decided and why; the level's files are made from them, never the other way round.
Layout (made 2026-12-28 as proposed; the user can still rename):
```
docs/campaign/README.md        the overall story, the order of the levels, each one's stage, decisions for all of them
docs/campaign/<level>.md       one level: story, goal, what it teaches, map, tribes and what they do, messages,
                               decisions with their reason, notes from each test
.claude/skills/make-level/     the skill: how to brainstorm, make, check and change a level
assets/levels/<level>/         the level itself (level-format.md "Making a level")
```
Stages of a level: idea, designed (the user agreed to its file), made, tested, done.

The loop the skill describes:
1. Brainstorm with the user, one level or the whole story; write the outcome in the design files. No level files yet.
2. Once the user agrees, make the level from its design file.
3. Check it before handing over: the test of our levels (`level_check.rs`), an aerial render, a run without a crash.
4. The user plays it and says what to change. Note it in the level's file, change the design first, then the level.
5. Repeat until the user calls it done. A change that touches the story or another level updates README.md too.

**The level's code, as the sandboxes** (the user's idea): one Rust function per level, like `GameMap::sandbox_walk`, and a
command that writes its files into `assets/levels/<level>/`. The game only ever loads the files.
- One difference: a sandbox builds a `GameMap`, a game already running, which holds much a level file has no place for.
  A level's function fills a `pop3_format::Level` and its `LevelHeader` instead, what `GameMap::load_original` reads. Terrain
  helpers of the sandboxes (hill, lake, ramp, grove) are worth sharing.
- To write once: the level writer and the command (done, `just make-levels`); then, here, a writer for the computer tribes'
  scripts in `pop3-ai-script`, from a readable form to a `cpscr` file, tested by reading back what was written. The first levels can do without scripts, but then have no messages.
- A test makes every level again and compares it with the committed files, so code and files never drift apart. A level
  changed by hand in an editor would fail it: the change goes into the code.

**Showing a change instead of describing it** (the user's idea): besides words, the user can edit the level in the game and
hand the result back; the session reads what was meant and changes the level's code.
1. The user opens the level paused (`GAME_SPEED=0`), so that nothing but their edits changes it, edits it with the world
  editor (Tab in dev mode: raise, lower, flatten, land bridge, plant a tree), and saves with F9.
2. The session compares the two itself, no command to write: `just shot` with `AERIAL=1` of the level, then of the save
  (`POP3_LOAD=file`), and closer views where they differ. A save is binary: when a picture is not enough (a slight change
  of height), the session reads the heights with a few lines of throwaway code, not kept.
3. The session says in words what it understood ("the pass north of the red village is wider"), and asks if unsure.
4. It changes the design file, then the level's code, in the code's own terms (a hill's radius, a bay added), never a list of
  cells. The result is close to the edit, not equal: it shows both from above, and the user says if it is right.

**Saying where** ("add a forest here"): the editor has no brush for units, buildings or scenery other than trees, so those
changes are said in words, with cells. In dev mode with the grid on (G), the game already writes the cell under the mouse
and its height at the bottom left: the user reads it and tells the session "a forest around 64, 70". Nothing to build.

**Live**: a Claude Code session on the user's machine beside the running game. It changes the level's code and writes the
files again; the user restarts the level and sees it.

Only if that proves too slow, not planned: a dev key opening a text field on the cell under the mouse, each note added
with its cell to a text file the session reads. No chat inside the game.

## Trends of the original's levels
**Done 2026-12-29: [level-design.md](../specs/level-design.md).** Wanted by the user: numbers showing what works and how hard the levels feel, to give ours the same curve.
To do before the levels are designed in detail.
- **At the start of a level:** tribes and alliances; people of each kind, the player's and the enemies'; wildmen;
  buildings standing; trees; land area, islands, distance to the nearest enemy; spells and buildings available, new ones
  since the level before.
- **What the enemies are set to do:** the peace time before the first attack, the size of the attacks and the time between
  them, how many people and which kinds they aim for, the spells they cast.
- **How:** all of it is read from the files, no game is run. The level files give the first group (`pop3-format`), the
  computer tribes' scripts the second (`pop3-ai-script`, its `ai_script_info` example): the turn conditions around each
  `ATTACK`, its numbers, and the tribe's attributes. An attack waiting on something else than the turn (enough people,
  a building, a variable) has no fixed time: count it apart, with its condition, and give the earliest turn it could be.
  An install is needed, so this runs on the user's machine.
- **Then:** the rules for attacks (campaign/README.md "How the enemies attack") get their numbers.
- **What is committed:** trends only, as ranges by part of the campaign (first levels, middle, last), in a new
  docs/specs/level-design.md that the skill reads. No table per level, no map, position, script or name: the
  per-level output stays in a scratch folder (AGENTS.md "Licence and original data").
- **Use:** each level's design file gives its own numbers beside the range for its place in our campaign, and why when it
  is outside. The ranges guide, they are not rules: ours has 12 levels, so its curve is steeper.

## Order of work
- [x] 1. Custom levels, done first (left: the user playing Two shores, docs/todo/level-data.md).
- [x] 2. The skill and the empty design files; the line for docs/campaign/ in AGENTS.md "Where things go".
- [x] 3. The trends (level-design.md) and the two other questions, by a spec session with an install, on the user's machine.
- [x] 4. The brainstorm with the user: the story, the list of levels.
- [x] 5. The script writer (`pop3_ai_script::source`, `Made::script`), and playing the levels in order (`campaign.txt`).
- [x] 5b. The tools for the land (level-format.md "Shaping the land"); Two shores made again with them.
- [ ] 6. The levels: all 12 made (2026-12-29); left: changed as the user plays them, by the loop above. Then archive this plan.

## Suggestions, to discuss
The first ideas; the list agreed since is in [campaign/README.md](../campaign/README.md).

| # | Idea | New | Goal |
|---|---|---|---|
| 1 | Tutorial: the tribe lands on an empty island | moving, huts, wood, Convert | reach a population |
| 2 | A small, passive neighbour | warriors, Blast | defeat it |
| 3 | An enemy on another island | Land Bridge | reach and defeat it |
| 4 | The shaman alone among wildmen | her spells only | build a tribe from nothing |
| 5 | An enemy that converts your people | temple, preachers | win them back |
| 6 | A village that drowns | boats | move the people in time |
| 7 | The shaman captive | firewarriors, spies | free her before the time is up |
| 8 | A strong, dug-in enemy | Lightning, Whirlwind | break its defences |
| 9 | Two enemy tribes | Volcano or Earthquake | defeat both |

- Make 1 to 3 first: the simplest, and enough to try the whole chain.
- 6 needs new code: nothing was found that makes the sea rise, and the original's sinking island is still in the backlog
  (docs/todo/buildings.md, effects 89 and 90). Cheaper: an enemy shaman eroding the island.
- 7 uses a building the original has too: its map and story must be clearly ours.
- A light story through the briefings, following one shaman from the first island to the last battle; or levels that
  stand alone.
