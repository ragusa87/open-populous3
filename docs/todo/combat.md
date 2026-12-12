# Combat backlog

Open work on combat. Facts and traced behaviour: [combat.md](../specs/combat.md). Priority tier: 1 (see
[TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave undone.

## Fights
- [ ] Fight poses in the CC0 unit sheets: strike, trade, kick, reel, shoved, and the 3 taunts (`Pose::fallback`
  stands in: idle, fall). Needs new clips authored in Blender and the baking pipeline
  ([unit-art.md "Planned poses"](../specs/unit-art.md#planned-poses-cc0-stand-ins)). Also the other kinds' taunt
  art, if the original has any (today only the brave's anims 48-50).
- [ ] Health, hit feedback and death animations for every unit type.

## Spotting
- [ ] [spec] The shaman's own look: which orders make her run the preacher's conversion scan ("Auto-attack": "shaman
  -> 0x51E7B0 only during some orders"), and what it does for her ([combat.md "Spotting"](../specs/combat.md#spotting)).

## Firebolts
- [ ] The line of fire (a building in the way), driving a vehicle towards an out-of-reach target, the shaman inside
  a building or vehicle losing half her life ([combat.md "Firebolts"](../specs/combat.md#firebolts)).
- [ ] The bolt's smoke trail (our own) and ground light; an angel's own reaction to being shot.
