# Combat

Our rules for health, fights, attacks on buildings and firewarriors' fire. The facts come from
rev/README.md (sections named below); the names here are ours. Tags: **[exe]** traced in the executable,
**[measured]** read live from the running game, **[ours]** our choice, **guess**.

## Health
- Per kind (`UnitKind::stats`, `kind_stats.rs`): full life (constant.dat values) and the life regained per heal
  ("Health and healing" [exe, measured]):

| Kind | Life | Heal |
|---|---|---|
| shaman | 2000 | 32 |
| brave | 1000 | 4 |
| warrior | 1800 | 6 |
| preacher | 1100 | 4 |
| spy | 600 | 4 |
| firewarrior | 700 | 6 |
| wildman | 32 (the exe's own, no `LIFE_` constant: rev/people.md "Starting and maximum life") | never |

- Each new person (`GameMap::spawn`, a level's shamans, a reincarnated shaman, a convert) gets its own full life,
  rolled once with the game's random draws (`Health::at_birth`, rev/people.md "Starting and maximum life"
  [exe, measured]): `life × 3/4 + roll % (life / 4)` for a kind that heals (a brave 750-999, a shaman 1500-1999),
  the full life for a wildman or an angel. The kind's life is the live `Balance`'s (`LIFE_<P>` from the install's
  `constant.dat` when one is loaded).
- Everyone heals on every eighth turn of the game (`unit::HEAL_EVERY`, phase 0: the same turn for all) [exe],
  whatever it does, fighting and stranded included; not in the air, drowning or dead.
- Past full by up to one heal [exe]: the original adds the heal while below full with no clamp, so life can end up
  over max by up to one heal's worth; the next heal tick then takes the already-full branch (`Health::heal_past_max`).
- In the air, a deadly hit does not kill at once: the unit flies on and dies on landing [exe].
- Struck by lightning, no healing: dead 17 turns later (spells.md "Lightning"). The angel of death never heals (`KindStats::heal` None).

## Fight numbers
- Per kind (`KindStats`): a blow's strength at full life (constant.dat values: 60, the warrior 360), a rank (brave,
  preacher, spy 1; warrior, shaman 2; firewarrior 3: the lower gives way in a full melee), a pace (turns per
  animation frame: the firewarrior 2, so its moves last twice as long) [exe, measured]. Wildmen never fight;
  firewarriors never join a melee already going on, but fight when challenged [exe].
- A blow hits `max(32, strength × life / max_life)`, × 3 when the attacker is bloodlusted (`combat::strength`) [exe];
  a bloodlusted defender then takes `>> BLOODLUST_HEALTH_SHIFT` (÷8) of that, and of a firewarrior's bolt too
  (`GameMap::damage`, independently of the attacker's own multiplier). Not yet: per-person maximum life
  (the original rolls it at birth in [3/4, 1) of the kind's, rev/people.md "Starting and maximum life").
- Move lengths in turns (`combat::move_turns`), × pace [exe, measured]:

| Move | Followers | Shaman |
|---|---|---|
| shove (the challenge's opening) | 6 | 4 |
| knocking blow | 6 | 4 |
| trading blow | 7 | 4 |
| clean blow | 7 | 5 |
| reeling | 7 (4 when knocked back) | 7 |

- `DamageKind::Melee`: hurts anyone alive; the shield blocks spells, not blows [ours, from the game].

## Attacking
- `Order::Attack { target }` (`Target::Unit` or `Target::Building`), from a left click on an enemy person or
  building with own people selected (`units::selection::attack_click`). Only those that may attack it go
  (`attack::may_attack`): both fight, other tribes, the target alive. A wildman is a valid target here (not for
  the automatic proximity scan, below): the original only confirms that scan skips it, whether an explicit
  player order also refuses one is untraced either way - a guess that it does not ([todo](../todo/combat.md)). A building only if it
  belongs to another tribe and wears down (`may_attack_building`): never a neutral one (a vault of knowledge, a
  totem), which is prayed at; a click on it gives the prayer orders as before. A firewarrior's attack throws fire
  from afar ("Firebolts").
- `Action::Attacking { target, to }`: walks a path to `to`, the person or the building's door, and stands there.
  Each turn before the coordinators `GameMap::tend_attacks` aims `to` at where the target is, planning again once it
  is a cell off, or, the attacker standing at `to`, at all (else it stood for good where its target had been, just out
  of reach); a target gone, dead or no longer an enemy stops the attack (Idle). While the target is in the air
  or tumbling, the attacker's stuck watch (units.md `Stranded`) starts afresh each turn [ours: it may be sliding where
  no route leads for a while, a steep quarter or past Armageddon's rim, which stranded its chasers]. A target hidden
  by a building's walls (knocked down in there, carried out, at home) is walked to by that building's door [ours,
  `attack_way`: no route leads through walls, and its attackers gave up with their arms up]. Once within
  reach of a person, a challenge starts (below).

## Challenge
A coordinator (`challenge::Challenge`, coordinators.md) for one attacker and one target, before a melee
("Pre-fight" [exe, measured]):
- Started in `detect_coordinators` (`GameMap::start_challenges`): an attacker within `FIGHT_REACH` (224) of a
  target that is in no coordinator, outside and on the ground, not drowning (left to it [ours]: each challenge from the
  shore started its drowning again, so it never drowned). Both join it (`Unit::join`): the attacker
  `Role::Charging` at its walking speed + a draw below a quarter of it, the target `Role::Waiting`. A target already
  in a melee is left alone for now (joining it comes with it). A third attacker within reach of a target already in a
  challenge stands beside the duel (`GameMap::waits_beside_duel`, `tend_attacks` holds it) and joins once the pair's
  own pre-fight has become a melee (`join_melees`): a third party never turns a challenge into a fight
  (rev/combat.md "Pre-fight waits, settling and juggling"). The original's wait is an 8-turn timer followed by
  a rescan; ours waits as long as the duel lasts. Ours used to escalate the challenge into a melee at once
  (`escalate_challenges`, a guess, removed). A shaman in her
  cast jump until it ends: a cast during a fight takes her out of it (an order), goes off, and the attacker
  challenges her again [ours: the original's rule for casting in a fight is not traced]. Joining drops a spell she
  held (`Unit::join`).
- Each turn: it ends, both released, when one is gone, dead, no longer linked (an order took it away) or of the same
  tribe, or when a charge lasts `CHARGE_TICKS` (40). The charger runs straight at the target (`Placed` gives the
  target's place when it moved). Within `SHOVE_REACH` (315) on both axes of a waiting target: `Shove`, 6 turns
  (shaman 4, × pace); with 2 left the target is thrown (`Push`, `PushKind::Melee`: the shield does not stop it, the
  target stays `Shoved` in the challenge) at 100 + a draw below 100 per turn, turned a third to two thirds of a turn
  from the way to the attacker (away from it), lift `SHOVE_LIFT` 48 [confirmed: rev/combat.md
  "Pre-fight" sub 7 - the exe's own kick sets the same BLOWN flag as a Blast push and only lands once the
  universal physics step clears it, i.e. a true airborne lift-and-land, not a ground slide]; no
  damage. Still again, it waits. The attacker charges again; reaching it again ends the challenge with `StartMelee`: a melee
  at the target's place.
- Already in reach when it starts, the attacker shoves at once.
- While waiting, the target faces the attacker (`WorldEvent::Face`, `Unit::face`: ours has no separate "held
  look-at" field - with nothing else moving its body while it only waits, setting the one `facing` field each turn
  reads the same) and taunts on a 1 in 8 chance per turn (`challenge::taunts`; rev/combat.md "Pre-fight",
  confirmed): kept on `Challenge::taunted` (the last turn it fired, and which of the 3 - `WorldEvent::Taunted`
  copies both onto the target's own `Unit::taunted` so the client's pose can read them without the coordinator).
  Drawn when it fires: one of the 3 original anims (48/49/50, animations.md - brave only, `Pose::TauntHide/Wave/
  Punch`, `units::art::original_anim`; other kinds and CC0 art fall back to idle), held for a short guessed window
  (`units::art::TAUNT_DISPLAY`) - *which* of the 3 plays is only confirmed "at random" [exe], the second draw that
  picks one here is not itself traced.
- Resolved: the original's no-shove option is a real level/script option (`0x89D17C` bit `0x40`, set/cleared by a
  level script token at `0x48E3D5` - never a debug/cheat switch), and it also disables Melee's own knockback
  variant, see "Melee" below (rev/combat.md "Pre-fight"/"Fight"). Ground sliding instead of `SHOVE_LIFT`
  is also resolved - it doesn't happen: both this shove and Melee's own knockback are genuinely airborne via the
  same universal BLOWN push physics as a Blast knockback (rev/README.md, same two sections). Ours:
  `GameMap::no_push`, set by a script's `TURN_PUSH OFF` and cleared by `TURN_PUSH ON` [guess: the trace gives the
  flag's OFF / ON tokens, not the command's name; `TURN_PUSH` is the one push-named ON/OFF command, ai-scripts.md];
  with it a challenger reaching its target starts the melee at once, and a knocking blow throws nobody back.
  The "third approach, a target at its building" is not a separate case: it is the same
  `Approach::PulledOut` building-occupant pull-out already described under "Attacking a building" below, just
  reached through a slower wait-then-approach-the-door lead-in instead of being thrown out immediately
  (rev/combat.md "Pre-fight", modes 1/2) - nothing left to implement here beyond what `PulledOut` already
  covers.


## Melee
A coordinator (`melee::Melee`) holding up to `MAX_FIGHTERS` (6) people of two tribes: one alone on its side in the
middle, the others in a ring around it ("Fight" [exe, measured]). Fighters are `Action::Melee { melee, place, stance }`.
- Started by a challenge (`GameMap::start_melee`): the middle where the target stands, the ring's turn drawn
  [guess: the original's first angle is not traced].
- Each turn, in this order:
  1. fighters gone, dead, unlinked or farther than `MELEE_LEASH` (2048) from the middle leave (`Release`);
  2. fewer than 2 left or one tribe left: it ends, everyone released, and the surviving tribe's win is tallied
     (`WorldEvent::FightWon`, `GameMap::melee_wins`: "Fight" [exe] `stats[winner][0] += 1`), separate from a
     per-tribe death tally a death increments for its OWN tribe (`GameMap::melee_deaths`, counted straight off a
     killing `DamageKind::Melee` blow in `apply_event` - the only source of that kind, so equivalent to the
     exe's own blow-resolution-step count: `stats[dead's own tribe][1] += 1`, rev/combat.md "Fight" - it
     counts losses suffered, not kills scored);
  3. the middle is the fighter alone on its side (the last one first); the fight moves onto it when it becomes the middle;
  4. on `RING_TURN` (every 32 turns, at its own phase): the fight relocates off unsuitable ground (`Melee::relocate`
     "Suitable ground for a fight" [exe]: its cell no building's, no-access or shore one, no other fight on it, its 4
     ring points walkable) to that building's door or else the nearest suitable cell, looked for 4 cells around [ours:
     then the nearest walkable one] - also run once when the fight is created, `GameMap::start_melee`), then the ring turns half a turn,
     then by 1 chance in 2 another 20° to 80° either way (`RING_EXTRA`);
  5. places (`ring_place`): the middle, the others at `RING_RADIUS` (180) around it at the ring's turn, + 90° with
     3 people, + 120° and 240° with 4, the 5th and 6th in the middle; `Placed` only when a place changed;
  6. each fighter on guard draws 0..16 and picks its opponent (the middle one any of the ring, the ring the
     middle one). Against an opponent on guard (`blow_on_guard`): the shaman 7/16 knocking, 9/16 clean; others
     5/16 knocking, 9/16 clean, 2/16 trading. Against a busy one near its place (`BUSY_REACH` 360), 4/16 of the
     time (`blow_on_busy`): clean, or with more than 2 people clean or trading by the draw's parity.
     A blow (`Struck`): the target loses the attacker's strength, and except a clean blow the attacker the target's
     (both at once, `DamageKind::Melee`); lives already lost this turn count. Both are then busy for the turn.
- A fighter's own cycle (`Stance`): `ToPlace` (walks to its place) → `OnGuard` within `PLACE_REACH` (12) →
  `Striking` (the blow's length) or `Reeling` (7 turns, 4 when knocked) → to its place again. A knocking blow
  against an on-guard follower (never the shaman) throws it back after it reeled: 35 + a draw below 70 per turn,
  away from the attacker, along the ground (`Staggering` until still).
- Fighters heal as anyone (see "Health").
- Joining (`GameMap::join_melees`, in `detect_coordinators` after the challenges): an
  attacker within `FIGHT_REACH` of a target in a melee joins it if it is of one of its two tribes and not a
  firewarrior, while there are fewer than 6; with 3 or more of its tribe there it joins only by replacing the one of
  lowest rank below its own (released). Then, both sides with 2 or more, the last of each leaves for a new
  one-to-one melee at the same place: a melee stays one against several ("Fight" [exe, measured]). A target reached
  while still only in a challenge (not yet a melee) is turned into one at once instead ("Challenge" above), so a
  third attacker joins the same turn rather than waiting out the duel's own pace.
- A fighter released from the melee (rule 1, or the fight ending) does not simply go idle if it had come from its
  own standing attack order: that order goes dormant for as long as the fight lasts and resumes, same target, once
  it is back on its feet (`Unit::join`/`Unit::release`, `resume_attack`) - this is how a target blasted out of
  reach gets chased again instead of forgotten (rev/combat.md "Resuming a fight cut short by a push"). A
  target with no attack order of its own (the common case) still just goes idle.
  How long the resumed order keeps trying before giving up is ordinary attack-order behaviour, nothing special to
  this case. Fights reported live as short, units "forgetting" they were attacked, were most likely this gap.
- The move's sounds, as a move ends (`Stance::Striking` names the one struck; client, sound.md "Fights"): a punch
  for a knocking or clean blow, a trading blow a punch, a warrior's a sword clash on a warrior or a sword flash and
  a grunt on anyone else. Still genuinely open: what the original's `0x89D167` flag (set
  whenever a fight/pre-fight involves the local player's own tribe) actually triggers - plausibly the fight music or
  an alert, unconfirmed. **Corrected (audio session):** it is the fight-music trigger. A continuous "in a fight
  involving you" signal, set every turn by the pre-fight and fight turns, plus an edge-triggered "a new fight
  involving you just started" pulse from the attack-order handler, copied each turn into the music object, where
  it picks the next drum loop (0 calm, 1 a local unit attacking, 2 a local unit in a challenge or melee: sound.md
  "Music and drums"). It is also the real mechanism behind the watchtower alert: manning a tower plays no siren of
  its own, it starts a fight (order kind 19) and this same signal fires (rev/ui.md "Watchtower sentry
  scan and alarm").

## Attacking a building
`crate::wreck` ("Attacking a building" [exe]); the attacker's own work, no coordinator except the pull-out.
- Occupants who see the attacker come out to fight it by themselves first ("Spotting": housed people look): the
  pull-out below only brings out those who never look (spies, wildmen; a preacher only for a priest), or when the
  attacker comes from outside every occupant's look.
- `Order::Attack` on an enemy building walks the attacker to its door (`AT_DOOR` 56 per axis), then in by the door,
  through the walls, to its middle (`Building::middle`, the shape's walk-in point; `Action::BreakingIn` with
  `to_middle`, `IN_MIDDLE` 112 per axis; `Unit::breaking_into`: never one of its people, so it is drawn and shows
  more as the building loses its pieces). There: an unfinished building is defended by whoever stands on it
  (`on_the_plan`: anyone the attacker may fight, its builders first of all): it goes for the nearest, then back.
  People inside: it hacks `HACK_AT_DOOR` (16) turns without damage (`Action::Hacking` with `evicting`), the
  building shaking, then pulls one of them out, at most one every `PULL_EVERY` (32) turns whoever attacks
  (`Building::pulled`; one that comes too soon waits there): carried from the middle straight out along the door
  line (`challenge::Role::Carried`, `carry_point`: `CARRY_SPEED` 130 a turn for `CARRY_TICKS` 18, about 4.7 cells,
  some 2 cells past the door; measured, rev/combat.md "Measured with blind occupants"), in a challenge
  (`Approach::PulledOut`), the attacker charging at it by the door; set down, it waits for the charge. The fight
  over: the attacker back onto the building from its door (`Unit::resume_after_fight`, so 16 more turns before its
  next pull); the one pulled out stays outside, idle. An occupant that went out on its own to fight walks back in
  once its fight is behind it (`Unit::return_after_fight`, an `Order::Enter` chained by `go_idle`). An attacker
  inside the building (walking in, hacking) is reached by its door (`GameMap::way_in`: the door first, then
  straight in through that building's walls) and, challenged there, carried out the same way with the fight
  outside, then goes back to the
  building (rev/combat.md "Occupants defending their building"); one that goes for someone it sees from there
  goes back to it too [ours: the original's kept order, not traced for this case]. The
  people of a building at build stage 3 or 4 are thrown out together by the first piece it loses (below), which
  is when they all fight by it. Not at the door, or not in the middle, within `WALK_TURNS` (64), it looks for a target
  again (steps 30 and 31 [exe], `GameMap::look_again`): an enemy on the building's cells or within a cell of its door,
  then back to the building, else the building again from its door [ours: which cells the original scans]. Empty: it
  walks to a spot round the middle at the type's reach (`hack_reach`: huts, gate, boat and balloon huts 256; drum
  tower, wall and guard post 32; temple and training huts 512; not in another building's walls, else the middle;
  the shaman the middle itself) and hacks for 8 + a draw below 16 turns, adding its kind's `sabotage` (brave, spy
  7; warrior 12; shaman 10; firewarrior 16) to the building's `wear` each turn; then to another such spot, and
  again. Someone gone in meanwhile: back to the middle first [ours]. A prison has no door for it: it is attacked,
  for good, from a spot `PRISON_REACH` (360) from its centre pushed out of its wall cells (`prison_spot`), on a
  side drawn at random [exe], ours from the attacker's id (`prison_side`), its own side when nobody can stand there
  [ours]. A unit standing in a building's walls walks
  through that building's walls (out by wherever is nearest).
- Who: brave, warrior, shaman and spy (`may_attack_building`; a spy alone sets it on fire instead, units.md
  "Spies"); the firewarrior shoots from range ("Firebolts"); never a preacher (its attack on a building finds
  nothing) nor the Angel of Death (never given the order).
- The building (`Building::tend_wear`, every turn, `GameMap::tend_building_wear` after the fires): it shakes
  `SHAKE_TICKS` (6) after each blow; its wear fades by one every 4 turns; at its limit (`wear_limit`: 2000; walls
  and gates 16 000; the prison 22 000; a vault never) the wear drops by the limit and it loses a piece of wood
  (`lose_a_piece`): damage smoke, everyone inside thrown out if its build stage was 3 or more before that
  (`Building::build_stage`: 4 × wood in it / its cost, 4 when finished), no repairs
  for `REPAIR_DELAY` (1200 turns); with no wood left it is destroyed (its people thrown out) and leaves ashes.
- What is no longer drawn of a building that lost wood (blows, fire, whirlwind, earthquake) flies off it (`explosion::lost_wood_flies`
  [client]): its highest polygons, the last piece everything left [ours: the original picks the faces of the stage lost,
  rev/combat.md "Burning, flooding, attacks and moving ground"].
- A Firestorm fireball wears every building within 2 cells of where it lands by the same 40, on its first turn
  (`PanickingBlast::wear`). Firewarrior bolts and Blast's own blast add wear too (`BLAST_DAMAGE_BLDG` 40 once per building the blast ever
  reaches, `firebolt::TARGET_DAMAGE` 100 when a bolt's own target is the building), feeding the same accumulator
  as hacking.
- Not yet: enemies standing on a plan counting as its people, the player
  warned once, the attack going on from where it stands when no way leads to its spot.

## Ashes
`crate::ashes` ("Building ashes" [exe]): a building destroyed by losing its last piece of wood (worn down by
attackers, burnt down) is removed and leaves its footprint cells (`walled_cells`) in ashes (`GameMap::burn_down`);
one removed any other way (a plan cancelled) leaves none.
- `GameMap::ashes`: up to `ASHES_SLOTS` (100) patches, oldest first; a new one when full clears the oldest.
- On `ASHES_EVERY` (every 16 turns, phase 0) every patch ages by 16; past `ASHES_FULL_TICKS` (6000) its darkness
  (127 when fresh) drops by 2 each time; at 92 or below the patch is gone: 6000 turns dark, then 18 steps (288 turns).
- Nothing is built on a cell with ashes (`placement::Blocked::Ashes`).
- Drawn: the terrain texture chars those cells (`terrain_texture::char_ashes`, our colour), less as they fade; the
  map's dirty rects redraw them when a patch comes, fades a step or goes. The base terrain texture itself now also
  reflects an ashed cell's darkness through the shared blend/cliff mechanism (`game_core::shading`,
  terrain-textures.md "cliff") feeding `Theme::cliff`'s remap — `char_ashes` stays wired alongside it for now,
  pending visual verification before removal ([terrain backlog](../todo/terrain.md)).
- Lava and earthquake ground share the same mark once they cool/fade (`lava::Lava::turn`, `WorldEvent::Scorch`):
  Volcano's flowing lava, its whole footprint in one shot once fading ends; Earthquake's static fissure, all its
  cells at once (they share one blend clock) once they drop below `GONE_BLEND`.
- The pointer resting on ashes shows a tooltip saying that nothing can be built there yet (`HoverTarget::Ashes`).
- They smoke while dark (`smoke::ashes`, `EffectKind::AshSmoke`): 6000 turns and up to 255 more, over where the building
  stood; thin grey puffs [ours] (`effects::ASHES`). Lava's and an earthquake's marks do not.

## Spotting
`crate::spotting` ("Auto-attack" [exe]): people who see an enemy attack it on their own, before the attacks are
followed each turn (`GameMap::spot_enemies`).
- Who: braves, warriors and preachers (`looks_for_melee`; a preacher only starts a fight with a preacher or a shaman,
  `attack::may_attack`, and defends itself like anyone when attacked), and firewarriors once reloaded, as far as they throw (`GameMap::looking`; any enemy person, in a melee or
  not: their own look is not traced); the preacher's sermon is its own look ("Sermon"); the shaman has her own look, below; spies and wildmen never look. On its kind's `look_every` (4 turns; preacher 2),
  phase 0.
- Never at a spy settled in the looker's own tribe's disguise (`Unit::fools`, units.md "Spies"), nor at someone
  listening to a sermon of the looker's own side or an ally's ("Sermon": a third tribe's fighters may).
- The preacher's own look (rev/preach.md "Preacher conversion") only fights another preacher or a shaman;
  anyone else it finds gets preached to instead, a separate state machine on the target
  (`PREACHEE_CONV_FREQ`/`_CHANCE`, constant.dat 200 / 3: a 1 in 3 roll every 16.7 s, the first after 8.3 s) that destroys the target and recreates it, same
  type, in the preacher's tribe. The link from its scan to that state machine is not traced yet.
- How far (`sight_now`, cells; per kind `sight` and `sight_at_work`: brave and warrior 5 and 1, preacher and shaman
  3 and 1, firewarrior 11 and 5, spy and wildman 0): idle, holding wood or hacking at a building, its full sight;
  walking on an order or attacking, `sight_at_work`, its own cell (the order bytes, corrected 2026-12-15:
  rev/combat.md "Auto-attack"; a self-issued attack's flag would give it the full sight, not modelled [ours]);
  working (cutting, picking up, flattening, building, hammering), `sight_at_work` too;
  praying at a totem or walking there (order kind 27, checked against the table 2026-12-30), `sight_at_work` + 2, a square of 3 x 3 cells,
  back to praying once the fight is behind it (`Unit::guard_order`: an attack of one's own outranks the order without erasing it);
  guarding a post (order kind 11: a camp fire or a computer's guard ring), its full sight, back to the post once the
  fight is behind it (`Unit::guard_order`);
  guarding the shaman, its full sight round itself, any enemy person (rev/ui.md "Guard the shaman"), back to guarding
  once the fight is behind it (`Unit::guard_after_fight`);
  stranded or breaking in, nothing; busy (fighting, panicking, thrown, casting, drowning,
  entering, inside, dead), no look at all; but idle in a hut (`GameMap::housed`), its full sight round where it
  stands inside, enemy buildings and fights included as when idle, and a hit takes it out of the hut at once to
  fight (rev/combat.md "Occupants defending their building"). A vehicle hut's crew inside looks at its own cell only,
  for enemy people, and goes back in after the fight (`GameMap::at_vehicle_hut`, "Training huts and vehicle huts"
  [exe]); the people of a training hut never look, only a pull-out brings them out.
  Someone already attacking what it finds keeps its order.
- The shaman's look [exe] (rev/combat.md "Auto-attack", `GameMap::priest_seen`): she never looks for an ordinary
  fight. Only while attacking (at a building: between its hacking spots, never while she hacks, measured), every 4 turns (phase 0), she checks for a free enemy preacher or shaman (not
  fighting, not listening, alive, visible, not allied, not a spy fooling her) in her square and, on a hit, drops her
  target and attacks it instead. She ignores ordinary enemies with this look, never preaches with it, and never
  looks when idle or walking; not during Armageddon, not as a ghost. Radius: her own cell (the computer's orders
  [exe]; a player's order might give 3 × 3 cells, the flag is not traced).
- What: the square of cells (sight rounded down to even, + 1) around it, row by row from a corner (`square`); the
  first match wins, not the nearest: an enemy person it may attack and that is not a wildman (0xFF tribeless,
  confirmed - rev/people.md "Wildmen"; `attack::may_attack` itself no longer excludes one on its own, an
  filter kept here as the trace's own scan has it), alive, outside, on the ground, not
  thrown and not listening to a sermon of its own side's preacher or an ally's (correction 2026-12-11: this said any
  sermon, a guess; the trace has ordinary attacks reaching mid-sermon candidates, "Sermon"), and not in a melee; when idle, also someone in a melee (to join it) or an enemy building it can wear
  down. It then attacks it (`Order::Attack`'s path) [ours: the original gives itself an "attack around this cell"
  order].
- `UnitGrid`: the living people outside by cell, sorted, built only on a look turn.
- Invisible people are never picked by this scan (`spotting::first_seen`). No tribe flag for seeing invisible people
  exists but the free-spells cheat ("Spending and other sources"), which ours does not have.
- Player orders (rev/orders.md "Order validation: invisible enemies, wildmen, empty trees"): another tribe's
  invisible person is not drawn, so it is never hovered and no attack order is given on it (`units::unseen`); a
  click on its cell is a plain move, which walks there and fights nobody (the original arms an "attack this cell"
  order with the attack cursor there, whose target check skips invisible people: the same outcome, ours has no
  attack cursor). An attack ordered while it was visible keeps going. A wildman is never a target
  (`attack::may_attack`): a click on one is a plain move. An ally's person may be ordered attacked
  (`GameMap::attack_goal` has no alliance test for people; never preached to); the auto-attack scan and the sermon
  scan leave allies alone.
- Joining a fight that is only starting (rev/combat.md "Starting a melee" [exe]): the original's candidate
  filter treats a person fighting (state 25) and one in a pre-fight/challenge (state 29) alike, neither excluded,
  and the scan runs every turn whether the looker is idle or busy. Ours still differs: a target in a melee is only
  taken when the looker is idle (to join it), a target in a challenge is attacked by anyone, who then waits beside the
  duel ("Challenge"). The later trace ("Pre-fight waits, settling and juggling") refines the filter: a person linked
  to a fight is rejected, its fight controller is the candidate for lookers able to join fights; a person in a
  pre-fight stays a candidate.
- A ghost's own scan is narrower (spells.md "Ghost Army", the real new combat mechanic): restricted to an enemy
  ghost or an enemy shaman, instead of the normal "any enemy" rule. Whether a ghost target is *scored* any
  differently by an ordinary (non-ghost) looker's own target selection is still open, not traced.

## Firebolts
`crate::firebolt` ("Firewarrior fire" [exe, measured]). Firewarriors (`KindStats::throws`) never charge, hack or
join a melee on their own attack (they still fight when challenged).
- Reach per axis (`bolt_reach`): 11 cells × the altitude band's percent (`cast_range::ALT_BAND_PERCENT`, the band
  `height / 128`), + 4 in a drum tower (not used yet), made odd, × 256 + 56 units: 9 cells low down, 11, 13, 15, up
  to 17 at the top.
- Attacking: it walks until its target (a person, or a building's door) is in reach with a line of fire, then stops there
  (`Unit::hold`); reloaded, it throws (`Action::Throwing`, 5 turns): two bolts start 96 units to each side at its
  height + 16, only the right one hits. Reload `RELOAD` 25 turns (36 from a tower, >> 3 bloodlusted), its last step
  only on a turn of four (`reload_step`): 25 to 28 turns between throws.
- A bolt (`Registry<Firebolt>` on `GameMap::bolts`, ticked first in the turn, `tend_bolts`): 512 units per turn in
  3D, homing on the target's middle (+ 16) or a building's door on the ground, arriving within one turn's move. The
  hitting one: every enemy person outside in that cell loses `CELL_DAMAGE` 100 (× 3 bloodlusted), the target also
  `TARGET_DAMAGE` 100 × its kind's share (`bolt_share`: the warrior 12/256, so 4; others all of it): a brave 200, a
  warrior 104, anyone else in the cell 100; `DamageKind::Fire` (a shielded target takes none but is
  thrown as anyone, `PushKind::Bolt`, rev/spell-effects.md "What Magical Shield stops"; its landing may hurt it).
  Those hit are thrown 64 per turn away from the thrower and 110 up; a warrior or preacher that lives only hops 36.
  Trees in the cell burn; a targeted building takes 100 wear and burns. A firewarrior target fires back at the
  thrower (`fires_back`, `WorldEvent::StrikeBack` after its push) unless it is already attacking or in a fight: whatever
  else it does (walking, working) it drops; thrown, the attack is chained for when it lands [ours: that part of the
  original is not read in detail].
- An Angel of Death (spells.md row 13): a firewarrior may shoot one (`attack::may_shoot`, by order or on sight) but
  never charges or challenges it. It flies above the cell, so only a bolt aimed at it reaches it, for its share
  alone, 25/256 of `TARGET_DAMAGE` (`SW_BLAST_DAMAGE_AOD` [exe], about a tenth), and it is never thrown [ours: the
  trace gives only the share]. Within its 8-cell panic, a firewarrior on open ground panics before it is in reach;
  from a drum tower it can shoot.
- Drawn: our own glowing ball per bolt (`firebolts` view); the throw pose (anim 7). The hitting bolt carries a warm
  additive glow on the ground under it (our stand-in for the original's dynamic ground light); every bolt drops a
  smoke puff where it is each turn, which rises 20 height units a turn, grows and fades over 4 turns (the original's
  puff 7/3 timings; our own grey balls, not its sprite).
- From a drum tower or a vehicle [exe]: the firewarrior looks for enemies and throws without getting out (it is the
  only kind that looks from inside or aboard). Its reach follows its altitude (`GameMap::altitude`: aboard, its
  vehicle's, so a balloon throws further; in a building, its level), the bolts start at that height; in a finished
  drum tower (`GameMap::in_tower`) it reaches 4 cells more across, reloads in `RELOAD_IN_TOWER` (36) and its target
  takes `TARGET_DAMAGE_FROM_TOWER` (400). An attack order reaches a passenger (`order_aboard`); aboard or inside, a
  target out of reach is waited for, it does not walk. [ours] A firewarrior driving its vehicle (the first passenger)
  drives it towards a target out of reach (`GameMap::chase`, `Vehicle::chasing`) when the vehicle is parked or already
  chasing, so a player's move goes first; again each time the target moves a cell, and the vehicle stops once it is in
  reach or the attack ends. A boat gets only as near as the water allows (the shore nearest the target). A passenger
  throwing never slows its vehicle, except a boat's driver: its speed is zeroed aboard a boat (only halved in a
  balloon), which the boat reads as "driver stopped" and slows to a stop (`Vehicle::driver_stopped`, vehicles.md;
  rev/angel-of-death.md "Driving: the driver is only a moving/stopped switch"). Drawn pedalling aboard while it waits, its
  throw pose while it throws.
- The line of fire (`GameMap::line_of_fire`, rev/combat.md "Line of fire" [exe]): from the thrower's height to its
  target's in 1 to 16 even steps of about 384 units (`LINE_STEP`), blocked where the ground is more than 140 above the
  line (`LINE_CLEARANCE`), the target's own place included; a building never blocks it, and one aimed at counts at its
  middle. Without one the target is out of reach in effect: the thrower walks on until it has one, and its own look skips
  whoever it could not shoot (`first_seen`). A bolt in flight is stopped by nothing: it slides over higher ground.
  [ours]: from a drum tower the line starts at its platform (250 up).
- Firewarriors standing together (`spread_throws`, rev/combat.md "Firewarriors standing together" [exe]): as one
  throws, the others of its tribe on its cell reload 0, 1, 2... turns sooner, which spreads their throws. Never below 0
  [ours: the original's count wraps round, leaving one idle for up to 21 s].
- A shaman targeted inside a building or aboard, in the bolt's cell, loses half her maximum life
  (`SHELTERED_SHAMAN_SHARE` 128/256) instead of a bolt's damage, and is not thrown [exe]; the others inside are not
  hit (only those in the open are).
- An Angel of Death shot does not react: no turn, climb or flight change (rev/angel-of-death.md "Angel of Death
  mechanics": only a whirlwind hit makes it spin). A ghost firewarrior's own bolt is done (spells.md "Ghost Army"): the throw animation
  plays, nothing follows on arrival.

## Sermon
`crate::sermon`: a preacher sits the enemies it sees down and preaches to them; now and then one joins its tribe
("Preacher conversion" [exe]; [game]: the user's account of the game).
- Who may be preached to (`may_preach`): an enemy brave, warrior, spy or firewarrior (`sermon::LISTENERS`,
  rev/preach.md "Sermon and wildmen timings": never a wildman, preacher, shaman or angel), alive, on the
  ground in the open, never someone aboard a balloon or a boat or inside [game, exe], not taken by another
  coordinator already.
- The start: the preacher's own scan starts every sermon ("Preacher conversion" [exe]: kind 32, "preach here",
  issued by the preacher's own scan at its own position, never by a player's order; what wakes the scan is not
  traced). On its look turn (every 2 turns), a preacher idle, holding wood, walking, stranded, preaching or ordered
  to attack anyone or anything sits down every enemy it may preach to in its look square (3 × 3 cells,
  `spotting::square`) at once; there is no walk-up, so attackers coming at it sit before they reach it. The scan
  takes over from whatever order it was carrying out: a move order's walk or an attack order waits at the head of
  its chained orders (`Unit::join_preaching`), picked up when the sermon ends. Walking does not narrow the
  preacher's look to its own cell as it does everyone else's (`spotting::sight_now`): its conversion look is a
  separate scan, not the melee one [game]. Ordered at someone it may preach to, it scans every turn once that one is in its square
  rather than only on its look turn, so the target's own spotting cannot challenge it first while the preacher is
  between look turns [game]; the scan still sits everyone in the square, not only the target. It then stands
  `Action::Preaching`, facing a listener. A preacher
  in a built drum tower preaches too, over 5 x 5 cells round the tower's door cell instead of its own 3 x 3
  (`sermon::TOWER_SQUARE`, "Sermon and wildmen timings" [exe]: from inside a building, standing on its door cell;
  ours: the drum tower, the one building a preacher stays in as a lookout), its listeners facing the door; it stays
  inside.
- The preacher's turn (`sermon::Pulpit`, `GameMap::tend_preachers`, "Sermon and wildmen timings" [exe]): a round
  of `ROUND` (840) turns, the book raised (anim 20) then held across the chest (21); a round over, it stops
  preaching if another order waits (its listeners freed), else starts another. Every 16th turn of a round
  (`GESTURE_EVERY`) it gestures 1 time in 2, anim 22 or 23 (50/50), voiced when it has listeners. With 4 or fewer
  listeners (`SWEEP_OVER`) it faces the first; with more it sweeps: every 16 turns to the next one, a snap turn or a
  40-turn slow turn (50/50; ours: one eighth of a turn every 10 turns, the facing being an octant). With no listener
  it preaches on, and stops once past 32 turns (`EMPTY_END`), its scan still sitting anyone who comes.
- A sermon per listener, kept as state on the two units involved rather than a separate coordinator object - the
  original does the same: no backing object of any kind, just a sub-state on the preacher and a resist-timer and
  striker reference carried directly on the listener itself [exe]. `Action::Listening { preacher, sitting, left,
  attempts }` on the listener carries everything a sermon needs, ticked by `GameMap::tend_sermons`
  (docs/specs/coordinators.md), not a coordinator. The listener sits (anim 18) and is locked [game]: no orders,
  dropped from its player's selection, until converted, freed or dead; a brave puts down the wood it carries
  [game]. It still heals and can be attacked:
  an attacker challenges it as anyone, which takes it out of its sermon, the others listen on [game]. A third tribe's
  fighters pick it on their own look too (`spotting`: ordinary attacks reach a mid-sermon candidate, 8 of 71 traced
  sermons ended so, rev/preach.md "Preacher conversion"); the preacher's own side and its allies leave it
  alone [guess: whose fighters those were is not traced; else the preacher's converts and guards would undo every
  sermon round them]. Coming from outside, a third party usually walks into the preacher's square first and sits
  down to listen as well; only a listener at the square's edge can be challenged from outside it. Preachers and
  shamans are never sat down, so they are the third parties that usually reach a listener [game], when ordered to:
  their own look attacks only a preacher or a shaman ("Spotting"). More listeners
  on one preacher convert faster only in the aggregate, never individually: each listener's own countdown and roll
  are entirely independent of every other listener's - this is a plain property of several independent timers
  running at once, not a group bonus.
- Each turn the sermon ends (the listener freed) when the preacher is gone, dead or no longer preaching (an order took
  it, or it was attacked or thrown (a bolt, a blast): every one of its sermons ends [game], and each freed listener attacks it back at once,
  `WorldEvent::StrikeBack` [game]; nothing else protects them: whether the preacher, free again, sits them down before
  they reach it is up to the usual rules: a bolt only makes a preacher hop (`firebolt::steady`), so a listener a cell
  away is sat down again on the preacher's next look, about 20 units before it could challenge it, while one right
  next to it challenges it first), or the listener is gone, dead or taken by something
  else. Its countdown: the first chance after half of `PREACHEE_CONV_FREQ` (100) turns, then every
  `PREACHEE_CONV_FREQ` (200), each give or take a sixteenth [exe, file: constant.dat 200, the exe's own 500 is
  overwritten at load]; a chance converts 1 time in `PREACHEE_CONV_CHANCE` (constant.dat 3) [exe, file]; in the
  tutorial (level 79 and 54) the first chance comes after the full 200 and always converts [exe, measured:
  rev/preach.md "Preacher conversion", Numbers]; a winning chance still waits while the preacher's tribe is at
  the population cap (`headcount::MAX_POPULATION`, 200), when it waits the next check.
- Conversion (`WorldEvent::ChangeOwner`, `Unit::change_owner`): the original destroys the person and makes one of
  the same kind in the preacher's tribe at its place [exe]; ours keeps the unit (same id and kind) and starts it
  afresh the same way: new tribe, plans, orders, work and wood gone, full health, no status. The convert then walks
  off to a point `sermon::WALK_OFF` (1280) from the preacher (a tower's door), in one of 64 directions rolled on the
  map's generator, at its speed plus up to a quarter (`WorldEvent::WalkOff`, `Unit::brisk`, "Sermon and wildmen
  timings" [exe]).
- Drawn: listeners sit down once (anim 18 over `SIT_TICKS`, 6 turns, the `Listening` countdown) and stay seated on
  its last frame (the generated sheets stand in with the prayer pose). The preacher follows its `Pulpit`
  (`units::art::sermon_pose`): the book raised as a round starts (anim 20, `Pose::PreachRaise`), held across the
  chest (21, `PreachHold`), each gesture played once from its start (22 `Preach`, 23 `PreachHigh`) [guess: one turn
  a frame, 11 / 11 / 8 frames by eye, animations.md "`HSPR0-0.DAT` by index"]; the generated sheets show their
  one preach clip for all four. Each voiced gesture speaks (`0x33` the player's preacher, `0xBD` another tribe's,
  sound.md). The convert chimes (`0x05`) and carries the conversion flash for `sermon::FLASH` (8) turns from
  `Unit::converted` (`convert_flash.rs`: `hfx0-0.dat` 1240-1247, one a turn, with an install; a gold star of ours
  without). The dev overlay draws a line from each preacher to each listener.
- Ours reads both through `Balance::sermons` (constant.dat with an install, the same 200 / 3 by default: a timing
  and a chance), about 42 s per conversion; the exe's pre-load 500 / 5 are not used. `GameMap::tutorial` gives the
  full-length first check that always converts: the tutorial's three warriors convert 16-18 s after the preacher
  stops (measured live, rev/preach.md "Preacher conversion", Numbers).
- What the trace settles (rev/preach.md "Preacher conversion", rev/orders.md "Command groups" [exe, measured]): a failed
  roll never falls back to melee on its own; the roll-failure branch only continues the candidate's listening or
  returns it to its ordinary default behaviour. The "preaching fails, then close combat" impression is a third-party
  attacker engaging the candidate mid-sermon (8 of 71 observed sermons). Kind 33 is not a preach order at all
  (it is the shaman's vault order, rev/orders.md "Vault order, guard-post groups and the multiplayer flag"):
  every sermon comes from the preacher's autonomous scan, which issues kind 32 ("preach here") and reaches the
  roll. Our own sermon end (a freed listener strikes back, `WorldEvent::StrikeBack`) approximates the third-party
  case through the preacher's own eligibility.
- Candidates are settled (rev/preach.md "Sermon and wildmen timings"): brave, warrior, spy and firewarrior
  of another, non-allied tribe; never wildmen, preachers, shamans or angels. `may_preach` matches (`LISTENERS`).
- Also settled there: a preacher inside a building on its door cell preaches over 5x5 cells instead of 3x3 (ours: the
  drum tower, above); kind 32 ("preach here") starts every sermon; no soul flies (the convert is created at the
  listener's spot with an 8-turn flash, not drawn yet); the halving of the first check is the tutorial flag; every
  eligible person in the square listens at once.
