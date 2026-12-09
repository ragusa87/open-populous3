# Combat backlog

Open work on combat. Facts and traced behaviour: [combat.md](../specs/combat.md). Priority tier: 1 (see
[TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave undone.

## Fights
- [ ] Joining a fight already starting (pop3-rev-analysis.md "Pre-fight waits, settling and juggling"): drop
  `GameMap::escalate_challenges`: the original never escalates a challenge from outside. An attacker whose target
  is in a pre-fight waits beside it (up to 8 turns, then rescans) and joins once the pair's own pre-fight has
  become a fight; people in a fight are not targets, their fight controller is (for lookers able to join fights);
  people in a pre-fight are. The scan runs whether the looker is idle or not ([combat.md
  "Spotting"](../specs/combat.md#spotting)).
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
- [ ] Check our targeting lets a third party reach a listener mid-sermon (the original's "preaching then melee"
  impression is that, not the sermon's own exit). Model the preacher's autonomous conversion as running
  regardless of a manual preach order and able to override it, not as the manual order rolling anything.
- [ ] Sermon (pop3-rev-analysis.md "Sermon and wildmen timings"): range 3 x 3 cells, 5 x 5 when preaching from
  inside a building on its door cell; every eligible person in the square is struck every even turn (no limit);
  candidates are brave, warrior, spy and firewarrior (update `may_preach`); first check at half
  `PREACHEE_CONV_FREQ` (full in the tutorial); anims 20 (raise, once), 21 (hold, up to 840 turns), 22/23
  gestures every 16 turns at 50 %, 24 never; a convert is created at the candidate's spot with the flash riding on
  it for 8 turns, sound 0x05 on the candidate; no soul flight.
