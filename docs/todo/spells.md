# Spells backlog

Open work on spells (casting, every spell's effect and look, the spell panel's art). Facts and traced behaviour:
[spells.md](../specs/spells.md). Priority tier: 1 (see [TODO.md](../../TODO.md)). Tick/remove an item in the commit
that does it; add what you leave undone. Mana and charging: [mana.md](mana.md).

## Casting
- [ ] Every spell flies from the shaman as a shot before it takes effect (spells.md "Casting", pop3-rev-analysis.md
  "From cast to effect"): only Blast's fireball does (`blast::Fireball`). Left for every other spell: the standard
  1400-unit/turn shot `CAST_RELEASE` into the cast (today they take effect the instant they release), homing on a
  targeted unit for the spells that follow one, and the deflection of burn, blast, lightning, whirlwind and insect
  shots 8 cells away by a shielded enemy on the target cell.
- [ ] Blast push ring order (pop3-rev-analysis.md "Who is pushed, how often, and the launch"): from ring 3 on, the
  cells of a ring come in MWSEARCH.DAT's own order (distance rings); ours sorts them by angle clockwise from +z
  (`blast::ring_walk`). Read the file from the install (keeping the computed order for `--no-original`): it decides
  which 5 friends a crowded last tick pushes.
- [ ] Tutorial Blast lesson (`TUTORIAL_AT=blast`; measured with `cargo run -p game-core --example cast_log --
  <levl2079.dat> <out.log>`, against pop3-rev-analysis.md "Range"): from marker 123 both are out of range (ours 7.51
  cells against 7.81). Still different: ours walks round the ridge to the shore (14.7 cells, 127 turns, casting at
  height 0) where the original steers straight at the target every turn with its usual sidestep (0.9 cell down the
  face); ours re-checks the range every turn and casts at once, the original every 4 turns, then one arrival turn,
  then about 7 turns of cast pose (0.45 cell inside the range); ours stops on the marker cell's centre exactly, the
  original within about 72 units of it per axis.
- [ ] Clicking with something highlighted (pop3-rev-analysis.md "Range", target point): the original replaces the
  ground point and cell under the cursor with the hovered thing's own position and cell. Ours does the same for
  units, vehicles, trees and wood piles (`hovered_aim_point`). Still different: a hovered building aims at its centre
  in ours but at its door point in the original, and an own person inside a building or vehicle stands for that
  building or vehicle there.
- [ ] Cast range rounding (pop3-rev-analysis.md "Range"): the original keeps the altitude band percents as
  percent × 256 / 100, truncated (band 4 is 119.9 %, ours 120 %), and splits each cell along its own diagonal for
  the caster's ground height (ours reads a few units higher on slopes). Both make our range very slightly longer.
- [ ] [spec] A spell learned from a vault (worship.md "Pyramids of knowledge"): with how many charges does it land?
  Ours: full [player, to confirm]. Also whether one already known is refilled, and whether a provided shot left
  on it (high nibble of the charges byte, pop3-rev-analysis.md "Charges and mana") is kept.
- [ ] Revisit the exposure decision (spells.md "Spell book": Bloodlust castable, Teleport sandbox only, Burn not
  castable) if a level or AI script is found that actually grants burn (1) or teleport (21): `from_model` drops both.
- [ ] Permanent vs this-level spell discoveries both resolve to `Known` (spells.md "Spell book"): make them differ
  once discoveries are carried from one level to the next by our own campaign progression.
- [ ] [spec] Bloodlust (model 20): which levels or scripts give it. Header bit 20 is only among levels 1 and 2's
  leftover bits, so today only a discovery thing can grant it (spells.md "Original spells").

## Panel and cursors
- [ ] Spell icons for `--no-original` (`assets/spell-hud`, `hud::spells::generated_glyph_path`): 14 of 20 drawn;
  missing Convert, Volcano, Armageddon, Magical Shield, Teleport and Bloodlust (their names stand in). Asset
  authoring. (Building icons for `--no-original` are unstarted too.)
- [ ] [spec] Magical Shield's and Bloodlust's original panel icons: none in `hfx0-0.dat` 1057-1074; Bloodlust's
  looks like a crane, in no PSFB bank nor the old `.DAT`/`.TAB` pairs. Their names stand in with the original files.
- [ ] [spec] Spell cursors: confirm 40 = Armageddon and 43 = Ghost Army (`virtual_cursor::spell_sprite`), and the
  gold arrow's frame order and speed. (The pause menu releases the mouse, so it shows the system cursor, not the
  gold arrow.)

## Effects and looks (several spells)
- [ ] Spell effects with the original's own animations: most are our own looks (spells.md table); lightning's
  original bolt sprites are not identified ([spec] where they live).
- [ ] The plain grey smoke puff (7/0x03, 4-turn life; pop3-rev-analysis.md "Blast's own cast chain"): a generic
  trail/puff primitive shared by Blast's chain, the firewarrior's bolt, small volcano fireballs and the lightning
  victims' trail. Not modelled.
- [ ] Thrown units bounce off buildings (pop3-rev-analysis.md "Lightning, from cast to corpse", the collision block;
  `game_core::physics` has no building test): when a flying unit's next position falls in a building's footprint
  cell (any height), step it back 8 units at a time against the sign of its x and z velocity until the cell is
  free, then reverse vel.x if the cell column changed, else vel.z. Applies to everything blown-mode physics moves
  (Blast, Lightning, Whirlwind throws, fight knock-backs).
- [ ] Plants, wood piles and fires burning too (burn cell 7/0x05, pop3-rev-analysis.md "Ground fire, ignited trees,
  and a burning building's flame"): only trees and the ground fire burn today.
- [ ] [spec] A burning tree's length to size 0 (`Tree::burning`, 127 turns, a guess): untraced, no known trigger
  arms it explicitly (the ground fire's own 24/22-turn countdown is a different timer).
- [ ] [spec] Do Volcano's fireballs and Blast's own direct blast set the "panicking" blast flag Firestorm's impact
  blast sets (spells.md "Panic from spells", pop3-rev-analysis.md "Blast push and flight")? Check before relying on
  the "panics" wording of "Per spell" rows 2 and 16.
- [ ] [spec] A person on fire's movement (`Unit::catch_fire`, person state 31): ours reuses Panic's; the trace only
  says it "runs about".
- [ ] [spec] A fireball landing on water: the splash/hiss (sound 0x55, hfx 1152) is not traced in detail; ours is
  silent and fireless. Whether Volcano's fireballs light ground fires at all was not re-examined.

## Armageddon
- [ ] Client (`armageddon.rs`, outcome.md "Armageddon"): a cast-confirmed screen flash, an arena atmosphere tint,
  per-tribe survivor bars (the lock and the orbiting camera are done).
- [ ] Tune the `[ours]` numbers (`GATHERING`, `STALEMATE`, the wedge layout) in play.

## Lightning
- [ ] Lightning's victims (spells.md "Lightning", pop3-rev-analysis.md "Lightning, from cast to corpse"):
  `game_core::lightning` deals `u16::MAX`, so bodies die on the spot and are not thrown. To do:
  - Strike: up to `KILLS` people of the target cell get life 0 and a 17-turn "struck" status instead; they stay
    persons for those turns, so the strike's own simple blast (radius 5 cells, 140 out, 98 up, 3 turns -
    `blast::effect`'s defaults) pushes them like anyone alive.
  - Struck turns: turn 1 normal pose, turn 2 `Pose::Carbonized` (97), then tumbling (19) while airborne; no
    healing, no drowning (a body landing in the sea floats on); on turn 17 the ordinary death wherever it is, in
    the air included. `status::LIGHTNING_STRUCK_STEPS` (combat.md) becomes this status.
  - Trail: every person the strike's blast pushes gets a counter 16 + rand(0..15): a smoke puff every turn, plus an
    ember (the fireball's glow sprite) while above 8 (the shared trail of "Blast push and flight").
  - The living within 5 cells are thrown too (100 damage a blast turn, 700 on a hard landing, drowning at sea):
    check against our blast once the building bounce exists.
  - Drawn bolt: for a ground-aimed cast, 3 cells short of the target towards the caster, 1024 over the ground,
    strands slanting down to the target; on a person, on the person. Kills, fire and blast stay at the target.

## Blast
- [ ] Re-check in play whether Blast still feels inconsistent ("sometimes too powerful, sometimes not enough",
  reported before building wear and the fireball flight were in). If it does, first audit `blast::effect` turn by
  turn against "Components" "Simple blast" and "Blast push and flight" (radius 2/4/5, 50 a turn, push within
  `PUSH_RANGE` 1280 cumulative, allies only the last turn); only ask for a live check of what the audit can't explain.

## Flatten and Land Bridge
- [ ] Flatten's sparkles as the original (pop3-rev-analysis.md "Flatten (effect state 31)"): 32 sparkles on a ring
  380 units inside the levelling edge, growing with it, each dropping a small sparkle (48 turns) as it goes round
  (ours: one on each point still reshaping).
- [ ] Land bridge: a smoke puff on every bridge cell every turn while it builds (a `WorldView` of the effect);
  balloons rise with it.
- [ ] Buildings on flattened or bridged ground are not re-levelled or collapsed (spells.md "Flatten", "Casting":
  after every cast, destroy buildings on uneven/flooded ground).

## Whirlwind
- [ ] Whirlwind's remaining catches (spells.md "Whirlwind"): a vehicle's spin then explosion (only the simple
  blast today; code not found in the whirlwind), an insect-plague bee caught (the bee's side not traced), plants
  (not modelled).
- [ ] Trigger the whirlwind's wood crack (a building losing a stage, also Earthquake's) and branch snap sounds:
  `SoundCue::WoodCrack`/`BranchSnap` exist, nothing plays them.
- [ ] [spec] Does the original colour our other alpha effects (`units/dust.rs`, `units/markers.rs`) through
  `data/alpha.dat`'s gold, like the whirlwind (`whirlwind.rs` [client]), rather than `blend::AlphaTable`'s `al0-X`
  cream?
- [ ] [spec] Play reports vs the trace (spells.md "Whirlwind", ours follows the reports): what a person thrown out
  loses on landing (reported: dies; traced: a flat 700; ours scales by speed); the funnel over the sea (reported:
  changes colour; traced: none in Direct3D); its end (reported: shrinks on the ground with a splash on water;
  traced: lifts 1350 up); its drawn height (reported too tall at 1440).

## Ghost Army
- [ ] The cast's tick-1 cosmetic mist burst (81 puffs) and the short (0.67 s) generic flash where a ghost dies
  (spells.md "Ghost Army"; both sounds are done): need a reusable flash/puff primitive.

## Volcano and lava
- [ ] Volcano fireballs' range and count (`volcano.rs`: 28 blasts at random points of the 6 × 6 area, a hard 3-cell
  limit); the original has no landing area (pop3-rev-analysis.md "Volcano fireballs"): each turn of cast turns
  115-150 a launch point 0-254 units from the centre, then 1/4 a burst of 0-7 small fireballs, 1/4 one big one
  (100 higher), 1/2 none; each flies from a random kick (horizontal 96-223 a tick any direction, vertical 256-383,
  -32 a tick, no drag) until it meets the ground: about 3-10 cells out on flat ground.
- [ ] Volcano fireball trails by size (`fireball_shot.rs` [client], today the same invented embers): small ones
  trail the grey smoke puff; big ones the cream smoke cloud (sprites 1224-1239, sprites.md): every tick 4 puffs
  along the path just travelled at frames +0/+4/+8/+12, each gone the next tick; one full 16-tick cloud where a big
  one lands.
- [ ] Lava's per-cell direction (spells.md "Volcano"): the original freezes it at the last height edit
  (pop3-rev-analysis.md "Volcano lava flow"); `lava::downhill` recomputes it every turn, so a channel can drift
  near ground still rising or falling.
- [ ] [spec] Earthquake's "possibly two lava flows" (pop3-rev-analysis.md "Per spell"): not confirmed enough to
  add a second patch.
- [ ] Bug, client only: a dev var that runs many ticks at once (`VOLCANO_TICKS=139` or more, `just shot`) can leave
  the terrain mesh (`world.rs` `rebuild_terrain`) frozen on its pre-cast state while `LavaView` (reading
  `CurrentMap` live) shows the risen ground. The simulation is right; `just video` from a live start is fine. Only
  via the bulk `map.run(N)` path with a static `FOCUS`, consistently around `volcano::SHAPING_TURNS`, not caused by
  the lava or fireballs, persists to `SHOT_FRAME` 200. Suspects: `TerrainDirty`/`TerrainPatches` dirty tracking
  (`TerrainPatches` is never written) or `dev.rs`'s catch-up vs the per-frame `SimClock` catch-up.

## Swamp
- [ ] End a swamp once 5 or more of its 3 × 3 cells are open sea (shores are fine) or lava-heated, checked every 4
  turns with its kill sweep, no slope test (pop3-rev-analysis.md "Per spell" 11).
- [ ] The player's "remove my swamp" command (sets its life to 0); [spec] which input sends it is not found.
- [ ] A world or aerial-map mark for a swamp (aerial icon hfx 81; pop3-rev-analysis.md "Swamp: drawing, and the
  reedy-grass / mist ground dressing"). Client only.

## Convert
- [ ] A tribe that "gives up and sulks" ending the effect at once (no such tribe state yet); the converted person
  gets a new id in the original (ours keeps the wildman's; also the site levelling's).
- [ ] [spec] The conversion flash (7/0x3A, 8 turns, shared with the site levelling and a preacher): its look
  (sprite/animation, size, where it stands) is not in the docs.

## Angel of Death
- [ ] Spawn an angel from the other sources (spells.md "Angel of Death"): the totem gift's Angel of Death reward,
  trigger type 5 and level 5's winged-death totem (worship and level-scripting work); only the spell and dev cast one.
- [ ] Visual guesses to confirm (pop3-rev-analysis.md "Angel of Death flight pose, wing beat and dive"): the
  building and tree tops it clears when not swooping (`BUILDING_TOP` 400, `TREE_TOP` 300) and a drum tower's
  platform (`TOWER_PLATFORM` 250) - the simulation keeps no object heights; the bank's rate back to level (56).
- [ ] The carry look-ahead skips the original's per-cell map bitmap (its meaning not traced, same section "Not
  traced").
- [ ] The scripted approach (same section): before its first scan the original angel flies to a point 6656 units
  off the local player's camera at height 2816, slows facing the camera 32 turns (roaring, pitched -45° at 34 a
  turn), then turns away and descends to 768; skipped in cheat mode, after 120 turns, beyond 12288 units or if the
  camera moves. Needs the caster's camera carried in the cast `Command` (a design choice).
- [ ] The wing loop's and transition's rate: 12 a second of game time `[ours]` until the original's draw rate is
  measured; whether it interpolates positions between turns (ours glides). (The climb-out freeze on key frame 112
  waits for the "statue to AoD" set-piece.)
- [ ] Mechanics not done (pop3-rev-analysis.md "Angel of Death mechanics"): the rival-angel scan is map-wide (trace:
  "nearby", no radius); its roar (sound); its shadow shattering into debris as it appears; attacking buildings for
  their own sake; its reaction to being shot; a panicked vehicle driver setting its vehicle off towards its last
  destination (a balloon near it unloading the driver).
- [ ] Our own guesses to confirm or replace: `ACCEL`, `TURN_RATE`, `CLIMB_RATE`, `CARRY_SPEED`, the throw's speed,
  angel-vs-angel damage (a quarter of the winner's health), the wear when it pulls someone out of a building, a
  dead angel's victim dropped alive, the area panic sparing people inside buildings, firewarriors' reaction on
  sight of an angel.
- [ ] [spec] Where the kill-count/duration check really lives (the unopened outer sub-states of state 28) and
  whether a per-kill hit-point cost exists; the angel-vs-angel damage scaling; building attacks and exclusions; how
  a dead angel leaves the game; whether the target scan ever picks a vehicle passenger (not re-read).
