# Combat backlog

Open work on combat. Facts and traced behaviour: [combat.md](../specs/combat.md). Priority tier: 1 (see
[TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave undone.

## Fights
- [ ] Wire the level/script no-shove option (it also turns off Melee's knockback) into our level/script handling;
  nothing reads it yet ([combat.md "Challenge"](../specs/combat.md#challenge)).
- [ ] Melee move sounds (ids in pop3-rev-analysis.md "Fight"; [combat.md "Melee"](../specs/combat.md#melee)).
- [ ] Fight poses in the CC0 unit sheets: strike, trade, kick, reel, shoved, and the 3 taunts (`Pose::fallback`
  stands in: idle, fall). Needs new clips authored in Blender and the baking pipeline
  ([unit-art.md "Planned poses"](../specs/unit-art.md#planned-poses-cc0-stand-ins)). Also the other kinds' taunt
  art, if the original has any (today only the brave's anims 48-50).
- [ ] Health, hit feedback and death animations for every unit type.

## Spotting
- [ ] The shaman's own look during some orders, and allies (who counts as an enemy) in the auto-attack scan
  ([combat.md "Spotting"](../specs/combat.md#spotting)).
- [ ] Attack orders on invisible enemies and wildmen (pop3-rev-analysis.md "Order validation: invisible enemies,
  wildmen, empty trees"): an invisible enemy cannot be hovered, so no "attack this person" order on it; standing
  still on the pointed cell it still arms the attack-cell order (attack cursor), but that order's target check
  skips invisible people, so the units walk there and fight nobody. No tribe sees invisible people except under
  the free-spells cheat. A wildman arms no attack order at all: the click is a plain move with the move cursor
  (ours lets it through). Allied people can be targeted by "attack this person" (no alliance test).

## Firebolts
- [ ] The line of fire (a building in the way), driving a vehicle towards an out-of-reach target, the shaman inside
  a building or vehicle losing half her life ([combat.md "Firebolts"](../specs/combat.md#firebolts)).
- [ ] The bolt's smoke trail (our own) and ground light; an angel's own reaction to being shot.

## Sermon
- [ ] Model the preacher's autonomous conversion as running regardless of a manual preach order and able to
  override it, not as the manual order rolling anything ([combat.md "Sermon"](../specs/combat.md#sermon)).
- [ ] Sermon leftovers (pop3-rev-analysis.md "Sermon and wildmen timings"): with more than 4 listeners the preacher
  sweeps (every 16 turns, a 40-turn slow turn or a snap turn), ours faces the first; the book raised (anim 20) then
  held (21) up to 840 turns, gestures every 16 turns at 50 % (22/23), voice 0x33 or 0xBD, then listeners released if
  another order waits, else again; a sermon ending only once past 32 turns with no listener (ours at once); the
  convert walking off at its speed plus up to a quarter (ours its plain speed).
- [ ] The conversion's look and sound (same section): the flash (7/0x3A, hfx 1240-1247) riding on the convert for 8
  turns, sound 0x05 on it (client; nothing drawn or played today).
