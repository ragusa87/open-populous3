# Combat backlog

Open work on combat. Facts and traced behaviour: [combat.md](../specs/combat.md). Priority tier: 1 (see
[TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave undone.

## Fights
- [ ] Joining a fight already starting: drop the `Link::Melee`-only, idle-only gate in `spotting::first_seen`. The
  original's auto-attack filter treats fight and pre-fight targets alike and scans whether the looker is idle or
  not ([combat.md "Spotting"](../specs/combat.md#spotting)); then re-check whether `GameMap::escalate_challenges`
  (a guess) is still needed.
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
- [ ] [spec] Can a player's direct attack order hit an invisible enemy (auto-targeting already ignores one)? And is
  there truly no tribe flag for seeing invisible people (none found): a live check with a revealed invisible unit
  against each tribe type would settle it.
- [ ] [spec] Does the original's explicit attack order really let a wildman through (ours does, `[ours]` guess;
  only the auto-scan's skip is traced)?

## Firebolts
- [ ] The line of fire (a building in the way), driving a vehicle towards an out-of-reach target, the shaman inside
  a building or vehicle losing half her life ([combat.md "Firebolts"](../specs/combat.md#firebolts)).
- [ ] The bolt's smoke trail (our own) and ground light; an angel's own reaction to being shot.

## Sermon
- [ ] Sermon timing is about 4.5x too slow: `sermon.rs` hardcodes the exe's pre-load defaults (500 / 250 / 1 in
  5); read `PREACHEE_CONV_FREQ` (200) and `PREACHEE_CONV_CHANCE` (3) from constant.dat (`Balance`), first roll at
  half the frequency. Tutorial levels 79 and 54: the first timer is the full frequency and that roll always
  succeeds ([combat.md "Sermon"](../specs/combat.md#sermon)).
- [ ] Check our targeting lets a third party reach a listener mid-sermon (the original's "preaching then melee"
  impression is that, not the sermon's own exit). Model the preacher's autonomous conversion as running
  regardless of a manual preach order and able to override it, not as the manual order rolling anything.
- [ ] [spec] Sermon residue: the building-target variant's meaning; the soul flying from preacher to convert; the
  halving flag of the first check; how many listen at once and from how far; whether the 5 preach phases
  (anims 20-24) play in order or one (`Pose::Preach` draws anim 22 only, a guess). Also the conflict on who can be
  a conversion candidate (combat.md "Sermon", do not change `may_preach` before it is settled).
