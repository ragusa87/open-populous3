# Praying (worship) backlog

Open work on totems, vaults and their rewards. Facts and traced behaviour: [worship.md](../specs/worship.md).
Priority tier: 1 (see [TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave
undone.

## Totems
- [ ] An exhausted totem's sink as the original, for every look: start the turn the last gift is given (during the
  stone totem's spiral, no hold), 3 units a turn to 700 / 600 / 550 deep, the winged death totem after 128 turns,
  sound 0x9F every 32 turns (ours: turn 2 s, hold 1 s, sink 4 s) ([worship.md "Totems"](../specs/worship.md#totems-scenery-9)).
- [ ] [spec] Stone totem: what it does after a completion that is not its last (or with no limit), and its smoke;
  other turns to try are listed in worship.md ([worship.md "Totems"](../specs/worship.md#totems-scenery-9)).
- [ ] A woken totem rising: the damage pass on a building standing at its place ([spec] its reach is not traced).
- [ ] Ground dust: draw the burst at ground − 112 as the original (our sprite anchor is its centre).
- [ ] Scenery 9 looks: the totem pole's swing (188/189) while active and prayed at; the stone head's morph between
  key frames 83/84 (ours turns the head); its sound 0xC1 per nod; the scales (150 head, 160 others).
- [ ] [spec] Gift targets still unhandled: effects 5 (level 9), 39 (level 21), 91 (level 5), 92 (level 22); the
  Angel of Death a type 5 trigger brings (level 5); what `NumOccurences` 0 means ([worship.md "Totems"](../specs/worship.md#totems-scenery-9)).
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
- [ ] [spec] Whether a totem's soft curve (`n < TriggerCount`) matches the game ([worship.md "Open"](../specs/worship.md#open)).

## Prisons
- [ ] Levels where the shaman starts imprisoned (level 15): lock her inside until freed. [spec] What protects her
  (a hit knocked her out and killed her live) and what ejects her ([worship.md "Open"](../specs/worship.md#open)).
