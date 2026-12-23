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
- [ ] The shaman's priest look while hacking a building (rev/combat.md "Auto-attack", measured): she looks only
  between hacking spots (the may-scan gate refuses her while she hacks), so an enemy priest on her cell is taken
  up to a whole hacking round late; check ours does not look while hacking.
- [ ] Guards (rev/ui.md "A guard's own look"): the original's escort re-steers every 4 turns, ours every turn.

## Attacking a building
- [ ] Occupants (rev/combat.md "Occupants defending their building"): whether the people of training, tower and
  vehicle huts look too.
- [ ] Attacking a building (combat.md "Attacking a building"): the original draws the side a prison is hacked from;
  ours takes the attacker's. The shaman's idle animation while she hacks (rev/combat.md "Attacking a building").
- [ ] Empty building reported hacked from the doorstep in play: ours breaks in through the walls
  (`Action::BreakingIn`), checked in a test with 4 of each kind on the sandbox; not reproduced. Ask for the level and
  the kinds.
