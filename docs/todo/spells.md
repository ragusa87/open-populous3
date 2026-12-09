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
- [ ] Tutorial Blast lesson (`TUTORIAL_AT=blast`; `cargo run -p game-core --example cast_log -- <levl2079.dat>
  <out.log>`, against pop3-rev-analysis.md "Range"): ours now stops at the marker inside the arrival tolerance,
  walks straight down the slope (half a cell, 4 turns) and casts on the turn after a range check. Still different:
  ours comes in range right on a check (the original 3 turns before one, so 0.45 cell inside); ours hits 10 turns
  after the cast, the original 12 (a 7-turn cast pose, the shot about 6 turns in: ours jumps 10 turns, releasing at
  6); the shaman is lifted 48 as the spell leaves (not drawn).
- [ ] Walk to cast with no charge left (pop3-rev-analysis.md "Walk-to-cast (person state 38) and move arrival"): the
  original walks 8 more turns, then stops; ours refuses the walk.
- [ ] Clicking with something highlighted (pop3-rev-analysis.md "Range", target point): the original replaces the
  ground point and cell under the cursor with the hovered thing's own position and cell. Ours does the same for
  units, vehicles, trees and wood piles (`hovered_aim_point`). Still different: a hovered building aims at its centre
  in ours but at its door point in the original, and an own person inside a building or vehicle stands for that
  building or vehicle there.
- [ ] Cast range rounding (pop3-rev-analysis.md "Range"): the original keeps the altitude band percents as
  percent × 256 / 100, truncated (band 4 is 119.9 %, ours 120 %), and splits each cell along its own diagonal for
  the caster's ground height (ours reads a few units higher on slopes). Both make our range very slightly longer.
- [ ] A spell learned from a vault (pop3-rev-analysis.md "Spell grants: vaults, Bloodlust, hidden spells"): +1
  charge (below the cap) and the learned bit, also when already known (no refill); a "once" reward adds +1 charge
  and +1 gifted without learning it; the gifted nibble is otherwise kept. Ours: full.
- [ ] Revisit the exposure decision (spells.md "Spell book": Bloodlust castable, Teleport sandbox only, Burn not
  castable) if a level or AI script is found that actually grants burn (1) or teleport (21): `from_model` drops both.
- [ ] Permanent vs this-level spell discoveries both resolve to `Known` (spells.md "Spell book"): make them differ
  once discoveries are carried from one level to the next by our own campaign progression.
- [ ] Bloodlust (same section): in single player only the "once" discoveries of level 16 (and levl2128) give it;
  header bits 18/20/21 never count in single player (un-learned at load), many levels carry them as filler. A
  discovered one gets its own panel tile and casts normally (measured on level 16); it never charges from mana.

## Panel and cursors
- [ ] Spell icons for `--no-original` (`assets/spell-hud`, `hud::spells::generated_glyph_path`): 14 of 20 drawn;
  missing Convert, Volcano, Armageddon, Magical Shield, Teleport and Bloodlust (their names stand in). Asset
  authoring. (Building icons for `--no-original` are unstarted too.)
- [ ] Magical Shield's and Bloodlust's panel icons (pop3-rev-analysis.md "Poses, invisibility, cursors and spell
  art"): `hfx0-0.dat` 408/409/410 and 411/412/413 (castable / faded / held). Use them.
- [ ] Spell cursors (same section): 40 = Armageddon and 43 = Ghost Army confirmed (full badge list there); the gold
  arrow plays POINT0 30-33 looping, one frame per drawn frame; a cast not allowed adds hfx 589 over the badge, out
  of range a walking figure (POINT0 80-83). (The pause menu releases the mouse, so it shows the system cursor, not
  the gold arrow.)

## Effects and looks (several spells)
- [ ] Spell effects with the original's own animations: most are our own looks (spells.md table); lightning's
  bolt has no sprites: screen lines (white, alpha 200) between strand points, a spark burst at the start and the
  flash hfx 1361 (pop3-rev-analysis.md "Poses, invisibility, cursors and spell art").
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
- [ ] A burning tree lasts 76 turns (pop3-rev-analysis.md "Spell grants: vaults, Bloodlust, hidden spells" and
  "Ground fire, ignited trees, and a burning building's flame"): -4 wood per turn, gone below 100 (a dormant stump
  left); ours 127 turns (`Tree::burning`).
- [ ] Panic from blasts (pop3-rev-analysis.md "Blast panic flag and burning people"): only Firestorm's impact blast
  panics; Volcano fireballs, Blast, Lightning and the rest only push. Enemies in a blast's centre cell get a short
  bright trail (16-31 turns) without panic. Fix "Per spell" wording and `volcano.rs`'s `panicking_blast`.
- [ ] A person on fire (person state 31, same section): its own movement, not Panic's: speed 110, a fully random
  new heading every 8 turns, loses `LIFE / 32` per turn (halved again under bloodlust), never put out, so it dies
  in about 32 turns (2.7 s) before its 70-turn timer; it cannot walk into water (drowns only if pushed in), scream
  sound 0x51 and a smoke trail each turn. Ours reuses Panic's.
- [ ] Fireballs on water (same section): a Firestorm fireball on water makes a splash (hfx 1152, 8 turns) with
  sound 0x55 and a second sound 0x2C, no blast, no fire. Volcano fireballs have no water case (they blast and burn
  as on land) and never make a ground fire themselves: only a tree in their landing cell catching fire brings one.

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
- [ ] Whirlwind's remaining catches (pop3-rev-analysis.md "Whirlwind leftovers"): a vehicle only gets the simple
  blast every active turn (50 damage a hit; the spin-then-explode state has no writer, keep ours blast-only); a
  caught bee spirals with the funnel 16-19 turns, then hangs where released, about 1440 up; plants (not modelled).
- [ ] Trigger the wood crack and branch snap sounds (pop3-rev-analysis.md "Guard posts (the camp fire)"): WoodCrack
  (0x12) on a whirlwind hit on a building (25 %) and on an earthquake knocking 100 wood off one; BranchSnap (0xD4)
  on a whirlwind hit on a tree with 100+ wood (50 %), on the falling branch. Nothing plays them in ours.
- [ ] Alpha colours (pop3-rev-analysis.md "Alpha tables and colour classes"): every alpha effect, the whirlwind
  included, goes through the level's `al0-X` (cream); `data/alpha.dat`'s gold is a fallback the game builds when
  it cannot find the file (it happened in the Wine rig). Switch `whirlwind.rs` to `blend::AlphaTable` like
  `units/dust.rs` and `units/markers.rs`; apply each draw class's default colour class and the funnel/dust
  overrides by ground (brown over land, cyan-grey over sea).
- [ ] Whirlwind vs the reports (pop3-rev-analysis.md "Whirlwind leftovers"): landing loss a flat 700 at 200 or
  faster (ours scales by speed; the throw always reaches it, so spies and firewarriors die); over sea the funnel
  turns cyan-grey (the reports are right; the rig showed gold); the end lifts 1350 up and the "splash" is the dust
  puffs still spawned at ground level, with sound 0x2C; drawn height 1350 plus the 50-pixel sprite (not 1440).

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
- [ ] Earthquake lava flows (pop3-rev-analysis.md "Earthquake lava flows"): 0, 1 or 2, each a 50 % roll at an
  all-land end cell of the fissure's long edge, growing 24 turns (not 192), then the 16-turn fade.
- [ ] Bug, client only: a dev var that runs many ticks at once (`VOLCANO_TICKS=139` or more, `just shot`) can leave
  the terrain mesh (`world.rs` `rebuild_terrain`) frozen on its pre-cast state while `LavaView` (reading
  `CurrentMap` live) shows the risen ground. The simulation is right; `just video` from a live start is fine. Only
  via the bulk `map.run(N)` path with a static `FOCUS`, consistently around `volcano::SHAPING_TURNS`, not caused by
  the lava or fireballs, persists to `SHOT_FRAME` 200. Suspects: `TerrainDirty`/`TerrainPatches` dirty tracking
  (`TerrainPatches` is never written) or `dev.rs`'s catch-up vs the per-frame `SimClock` catch-up.

## Swamp
- [ ] End a swamp once 5 or more of its 3 × 3 cells are open sea (shores are fine) or lava-heated, checked every 4
  turns with its kill sweep, no slope test (pop3-rev-analysis.md "Per spell" 11).
- [ ] The player's "remove my swamp" command (sets its life to 0): Shift + right button release over one of your
  own swamps (pop3-rev-analysis.md "Spell grants: vaults, Bloodlust, hidden spells").
- [ ] A world or aerial-map mark for a swamp (aerial icon hfx 81; pop3-rev-analysis.md "Swamp: drawing, and the
  reedy-grass / mist ground dressing"). Client only.

## Convert
- [ ] A tribe that "gives up and sulks" ending the effect at once (no such tribe state yet); the converted person
  gets a new id in the original (ours keeps the wildman's; also the site levelling's).
- [ ] The conversion flash (7/0x3A, same section): an 8-frame alpha billboard (hfx 1240-1247, 100 x 100) standing
  on the ground at the convert, 8 turns.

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
- [ ] Angel constants (pop3-rev-analysis.md "Angel of Death: end, kills, rivals, buildings and flight constants"):
  acceleration ×38/32 (min +4) up, ×30/32 down; turn 56/2048 (112 closing in); closing speeds 160/200 (not
  standoffs); climb 8/16/48/64/12 by phase; floor = ground or building/tree top + 100, no fixed clearances;
  throw +400 and vertical 138; angel vs angel: each loses the other's whole life (ours a quarter); a pulled-out
  occupant costs its building one wear step; panic once per grab on 3 x 3 cells round the target; only
  firewarriors auto-shoot an angel; a released victim goes on fire (state 31), never dropped alive.
- [ ] Angel end rules (same section): duration/kill checks skipped mid-carry; time or kills up: 16-turn exit;
  life <= 2: shatter + blast; tribe wiped: explode. The victim loses its life on release; the angel pays nothing.
  Whether the target scan picks a vehicle passenger is still not re-read.
