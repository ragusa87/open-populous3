# Praying (worship) backlog

Open work on totems, vaults and their rewards. Facts and traced behaviour: [worship.md](../specs/worship.md).
Priority tier: 1 (see [TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave
undone.

## Totems
- [ ] An exhausted totem's sink as the original, for every look: start the turn the last gift is given (during the
  stone totem's spiral, no hold), 3 units a turn to 700 / 600 / 550 deep, the winged death totem after 128 turns,
  sound 0x9F every 32 turns (ours: turn 2 s, hold 1 s, sink 4 s) ([worship.md "Totems"](../specs/worship.md#totems-scenery-9)).
- [ ] Stone totem re-arm (rev/worship.md "Worship: totem re-arm, head damage, gift effects, cinematic,
  prison"): after a non-final firing it snaps back to its fresh pose one turn after the gifts; no reverse
  animation, no smoke; `NumOccurences` < 0 stays twisted.
- [ ] A head rising or sinking (same section): 3 x 3 cells, every 32 turns a quarter of each building cell's wear
  threshold; at the end of a rise a full-threshold hit, plans deleted, and flammable trees/plants set on fire.
- [ ] Ground dust: draw the burst at ground − 112 as the original (our sprite anchor is its centre).
- [ ] Scenery 9 looks: the totem pole's swing (188/189) while active and prayed at; the stone head's morph between
  key frames 83/84 (ours turns the head); its sound 0xC1 per nod; the scales (150 head, 160 others).
- [ ] Gift effects (same section): 5 sets the trees it sits on alight (level 9), 39 is a cosmetic explosion (level
  21), 91 is the statue-to-angel set-piece giving an angel to the praying tribe (level 5), 92 fills every learned
  spell's charges (human) or sets the bank to max (computer). `NumOccurences` 0 = unlimited.
  Level 21's walk-in triggers' targets (effects 75, 79, 85) wait for walk-in triggers themselves.
- [ ] Client `TotemView` keyed by `TotemId` instead of the `Vec` index (cleanup, with the building/unit views).

## Pyramids and rewards
- [ ] Reward icon over a vault: the dynamic ground light under the glow ([worship.md "Pyramids of knowledge"](../specs/worship.md#pyramids-of-knowledge-vaults)).
- [ ] Generated pyramid: fold its capstone like the original's top (a separate mesh in
  `tools/generate_buildings.py`).
- [ ] HUD: show the gauge and who is praying over the totem/pyramid in the world (the tooltip has the bar).
- [ ] Discovery cinematic leftovers: the frame rate its frame counts mean (ours guesses 30 a second, `BUILDING_FLIGHT`
  / `SPELL_FLIGHT`; [spec] live check); stop sound 0xCE 24 frames into the flight to the panel (needs a stoppable
  one-shot); the burst's trails (sprites 318-321, bank not identified) and its heading (ours towards the middle of
  the view); the panel kept open 4 more turns; the fallback start when the vault is out of view; mana and other
  rewards' swirl cinematic (untraced) ([worship.md "Pyramids of knowledge"](../specs/worship.md#pyramids-of-knowledge-vaults)).

## Prisons
- [ ] Levels where the shaman starts imprisoned (level 15; rev/worship.md "Worship: totem re-arm, head damage,
  gift effects, cinematic, prison"): a shaman placed on a prison at load is its occupant and paces inside instead of
  going to her site; while any prison stands, a Lightning cast by another tribe kills her wherever it lands; when
  the prison is worn down (threshold 22 000, never burns, whirlwinds skip it) she walks to its door, stands 32
  turns while her tribe's idle braves around her kneel, then is free, and its attackers are released. Check on
  level 15: break the prison before the computer's countdown ends and the shaman walks out; wait, and its shaman
  comes to cast the Lightning that loses the level.
