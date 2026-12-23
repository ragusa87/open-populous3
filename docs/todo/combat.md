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
- [ ] Guards defending the shaman (rev/ui.md "Guard the shaman", "A guard's own look"; units.md "Guard the
  shaman"): a guard keeps its full sight while guarding (`spotting::sight_now`: its kind's `sight`, not 0), round itself, and
  attacks any enemy person it sees as an ordinary self-issued attack layered on the guard order (a spy never
  looks); when that fight ends, it resumes `Order::Guard` and walks back to her. The original's escort re-steers
  only every 4 turns (ours every tick: keep, or align).

## Attacking a building
- [ ] Attacking a building as the original (rev/combat.md "Attacking a building", corrected 2026-12-23): the
  attacker walks in by the door to the building's middle (the shape's walk-in point, never one of its
  occupants) and stays there: 16 turns of axe and shaking without damage, then it pulls one occupant out towards
  the door, at most one per 32 turns per building (the building's own clock, whoever attacks); the duel over, it
  starts again from the door. Occupied, ours hacks at the door and pulls onto the porch: walk in to the middle
  first. Empty: it hacks at a random angle around the middle at the building type's distance (huts, gate, boat
  and balloon huts 256; tower and wall 32; temple and training huts 512; the prison 360 from its centre, pushed
  out of the footprint), 8 + rand(16) turns, then another spot; the shaman hacks at the middle itself. Ours uses
  `WANDER` (360) for every type: take the per-type distance.
- [ ] Who attacks a building (same section): brave, warrior, shaman (her 10 a turn, idle animation) and a spy in
  a mixed selection go to the door; the firewarrior shoots from range (as ours); a preacher's attack on a building
  finds nothing and ends (it never hacks, ours: it hacks); the Angel of Death is never given the order (never in a
  player's selection) and never hacks.
- [ ] Empty building reported hacked from the doorstep in play: ours breaks in through the walls
  (`Action::BreakingIn`), checked in a test with 4 of each kind on the sandbox; not reproduced. Ask for the level and
  the kinds.
