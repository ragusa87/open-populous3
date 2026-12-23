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
- [ ] Guards (rev/ui.md "A guard's own look"): the original's escort re-steers every 4 turns, ours every turn.

## Attacking a building
- [ ] The pull-out throw (rev/combat.md "Attacking a building", "Measured with blind occupants"; combat.md
  "Attacking a building"): the original carries the pulled person straight out along the door line at a steady
  ~130 units a turn for 17-19 turns (~4.7 cells from the middle, ~2 cells past the door), then the duel there;
  ours throws it at `PULL_SPEED` (100) with `PULL_LIFT`. The same carry takes an attacker challenged by an
  occupant at its spot (rev/combat.md "Occupants defending their building").
- [ ] After the duel (same sections): a pulled-out occupant that wins stays outside, idle; ours sends it back in
  (`Unit::return_after_fight`). One that went out on its own and won walks back in (as ours).
- [ ] Occupants (rev/combat.md "Occupants defending their building"): the challenged attacker's walk back out
  (~150 a turn, ~4.7 cells) is not modelled; whether the people of training, tower and vehicle huts look too.
- [ ] Attacking a building (combat.md "Attacking a building"): the original draws the side a prison is hacked from;
  ours takes the attacker's. The shaman's idle animation while she hacks (rev/combat.md "Attacking a building").
- [ ] Empty building reported hacked from the doorstep in play: ours breaks in through the walls
  (`Action::BreakingIn`), checked in a test with 4 of each kind on the sandbox; not reproduced. Ask for the level and
  the kinds.
