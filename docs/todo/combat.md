# Combat backlog

Open work on combat. Facts and traced behaviour: [combat.md](../specs/combat.md). Priority tier: 1 (see
[TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave undone.

## Fights
- [ ] Fight poses in the CC0 unit sheets: strike, trade, kick, reel, shoved, and the 3 taunts (`Pose::fallback`
  stands in: idle, fall). Needs new clips authored in Blender and the baking pipeline
  ([unit-art.md "Planned poses"](../specs/unit-art.md#planned-poses-cc0-stand-ins)). Also the other kinds' taunt
  art, if the original has any (today only the brave's anims 48-50). The reel (anim 14) is the hit feedback: the
  CC0 sheets fall back to idle for it.

## Spotting
- [ ] [spec] A live check of the shaman's priest look (rev/combat.md "Auto-attack"): sent to attack, an enemy
  preacher walking onto her own cell: she switches; an ordinary enemy: she does not. A player's order never carries
  the self-issued flag (traced), so her look is her own cell and people on a player's order use sight at work.
- [ ] [spec] Guards defending the shaman ([units.md](../specs/units.md) "Guard the shaman",
  rev/ui.md "Guard the shaman"): ours look for nothing while guarding (`spotting::sight_now` 0), so they never fight
  for her. The trace saw guards join her fight ring: what is a guard's own scan (radius, from her or from itself,
  only her attackers or any enemy), and does it go back to guarding after the fight?

## Attacking a building
- [ ] [spec] An occupied building ([combat.md "Attacking a building"](../specs/combat.md#attacking-a-building)):
  ours hacks 16 turns at the door, then pulls one person out every 32 turns onto the porch. Requested in play: the
  attacker walks in by the door, kicks the people out, fights them, then wears it down from inside. A live check:
  does the attacker go in before anyone comes out, and are they thrown out one at a time or all at once?
- [ ] [spec] Who attacks a building by going in (same section): ours, every walking kind but the firewarrior
  (bolts from range) and the spy (arson). Requested in play: every kind but the Angel of Death. Do firewarriors,
  preachers and the shaman sent at a building go to its door and in, and does the Angel of Death attack buildings?
- [ ] Empty building reported hacked from the doorstep in play: ours breaks in through the walls
  (`Action::BreakingIn`), checked in a test with 4 of each kind on the sandbox; not reproduced. Ask for the level and
  the kinds.
