# Level scripting (triggers) backlog

Open work on the level's trigger things. Facts and traced behaviour: [level-format.md](../specs/level-format.md)
"General (6), model 6, trigger" and "Triggers in the game", [ai-scripts.md](../specs/ai-scripts.md) "Level events".
Priority tier: 2 (see [TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave
undone.

Done (level-format.md "Triggers in the game"): prayer triggers 0/3/5 on totems (re-arm lengthening, negative
`NumOccurences`, type 3's delay, walk-ins by `PrayTime`), library triggers on vaults, trigger
targets (discoveries, effects, hidden things revealed), script-fired `TRIGGER_THING` (`trigger::LevelTrigger`),
walk-in, timed and tribe-gone triggers firing on their own (`trigger::Watch`).

- [ ] Forge World (rev/ai.md "Forge World"), once multiplayer has a lobby: while its 30 s start phase runs, skip
  every trigger and the idle helper (no plan join, no house search). Single player is unaffected.
- [ ] [spec] Smoking holes on a lava level [player]: small holes in the ground smoke, and unless the player fills them in time (Land Bridge,
  Flatten) they set off a spell, an Earthquake as far as remembered. They are all there from the level's start, none
  opens later [player]. Nothing in our notes names them. Which level, and:
  - What a hole is in the files: a thing (which class and model), an effect such as 64 "lava gloop" or 67 "smoke cloud constant"
    (level-format.md "Effect (7)"), or only low ground at a marker? How many, how deep and wide?
  - Who watches it: a script (`GET_HEIGHT_AT_POS` at markers, then `TRIGGER_THING`), a trigger, or the engine itself?
  - When it counts as filled: the height tested, on one point or several; does the smoke stop at once, can it open again?
  - The time left: how long, one clock for all or one each, shown to the player or not, any message (its text number)?
  - What goes off, turn by turn: which spell or effect (an ordinary Earthquake with its sunk half and lava, or something else), centred where
    (on the hole, on the player's village), of which tribe; any warning just before (more smoke, a sound, a shake)?
  - Its harm: how far, to people, buildings and ground, the player's only or everyone's?
  - After: is the hole gone, still smoking, deeper; does the same one go off again, after how long, and without end?
  Our campaign's level 5 waits for these answers (docs/campaign/README.md), with a map and event of its own.
