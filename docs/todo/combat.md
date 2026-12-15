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
- [ ] Shaman look (`spotting`): only while she carries out an attack order (a cell or a person), every 4 turns,
  scan her own cell for a free enemy preacher or shaman (not fighting, not listening, alive, visible, not allied,
  not a disguised spy) and retarget to it with an attack round her cell; she still never looks otherwise and never
  for ordinary enemies ([combat.md "Spotting"](../specs/combat.md#spotting), rev/combat.md "Auto-attack").
- [ ] Look while walking or attacking (`spotting::sight_now`): the original's move and attack orders use
  `sight_at_work` (own cell for braves and warriors), not no look; only a few order kinds never look. Make
  `Action::Walking`/`Action::Attacking` give `sight_at_work` ([combat.md "Spotting"](../specs/combat.md#spotting),
  rev/combat.md "Auto-attack" byte table).
- [ ] [spec] The order flag a player's order carries (rev/combat.md "Auto-attack": the self-issued flag decides
  sight at work vs full sight on an order, and the shaman's own cell vs 3 × 3), and a live check of the shaman's
  priest look (sent to attack, an enemy preacher walking by: she switches; an ordinary enemy: she does not).
