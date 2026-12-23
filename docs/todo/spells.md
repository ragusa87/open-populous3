# Spells backlog

Open work on spells (casting, every spell's effect and look, the spell panel's art). Facts and traced behaviour:
[spells.md](../specs/spells.md). Priority tier: 1 (see [TODO.md](../../TODO.md)). Tick/remove an item in the commit
that does it; add what you leave undone. Mana and charging: [mana.md](mana.md).

## Casting
- [ ] A spell's target person (rev/spells.md "Range", "When a click is on a person"): the original has no distance
  rule; the hovered person (its drawn sprite rectangle holding the cursor, the last drawn, i.e. frontmost) is the
  target and the cast carries it. Ours: the command carries a point and a person within a quarter of a cell of it
  is taken; the client's hover is within `HIT_PX` of the feet-head segment, nearest. Carry the hovered person's id
  in the cast `Command` instead (and hover by sprite rectangle, frontmost). A person on a drum tower's platform is
  never hovered by its sprite. (Which shots follow their target is settled: `Spell::follows`.)
- [ ] Tutorial Blast lesson (`TUTORIAL_AT=blast`; `cargo run -p game-core --example cast_log -- <levl2079.dat>
  <out.log>`, against rev/spells.md "Range"): ours now stops at the marker inside the arrival tolerance,
  walks straight down the slope (half a cell, 4 turns) and casts on the turn after a range check. Still different:
  ours comes in range right on a check (the original 3 turns before one, so 0.45 cell inside); ours hits 10 turns
  after the cast, the original 12 (a 7-turn cast pose, the shot about 6 turns in: ours jumps 10 turns, releasing at
  6); the shaman is lifted 48 as the spell leaves (not drawn).
- [ ] Clicking with something highlighted (rev/spells.md "Range", target point): the original replaces the
  ground point and cell under the cursor with the hovered thing's own position and cell. Ours does the same for
  units, vehicles, trees, wood piles and buildings (their middle, `hovered_aim_point`). Still different: an own
  person inside a building or vehicle stands for that building or vehicle there.
- [ ] The caster's ground height in the cast range (rev/spells.md "Range"): the original splits each cell along its own
  diagonal, ours reads a few units higher on slopes, so our range is very slightly longer.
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
- [ ] Spell cursors (same section): 40 = Armageddon and 43 = Ghost Army confirmed (full badge list there); the gold
  arrow plays POINT0 30-33 looping, one frame per drawn frame; a cast not allowed adds hfx 589 over the badge, out
  of range a walking figure (POINT0 80-83). (The pause menu releases the mouse, so it shows the system cursor, not
  the gold arrow.)

## Effects and looks (several spells)
- [ ] Spell effects with the original's own animations: most are our own looks (spells.md table); lightning's
  bolt has no sprites: screen lines (white, alpha 200) between strand points, a spark burst at the start and the
  flash hfx 1361 (rev/spell-art.md "Poses, invisibility, cursors and spell art").

## Armageddon
- [ ] Tune the `[ours]` numbers (`GATHERING`, `STALEMATE`, the wedge layout) in play.

## Earthquake and lava
- [ ] Earthquake's sink is the half of the 8-cell disc picked by the fissure's own roll, the fissure along its
  straight edge (rev/fire.md "Earthquake lava flows", table of the 4 ways); ours sinks the whole disc and rolls
  the fissure separately. (Flow directions: `lava::downhill` reading the live ground matches the original, which
  recomputes them around every height edit once a turn.)

## Blast
- [ ] Re-check in play whether Blast still feels inconsistent ("sometimes too powerful, sometimes not enough",
  reported before building wear and the fireball flight were in). If it does, first audit `blast::effect` turn by
  turn against "Components" "Simple blast" and "Blast push and flight" (radius 2/4/5, 50 a turn, push within
  `PUSH_RANGE` 1280 cumulative, allies only the last turn); only ask for a live check of what the audit can't explain.

## Flatten and Land Bridge
- [ ] Flatten's 32 sparkles go round their ring 91/2048 of a turn every turn (`sparkles::RING_TURN`, ours 64),
  rev/spell-effects.md "Flatten (effect state 31)".

## Whirlwind
- [ ] A bee caught by the funnel spirals with it 16-19 turns, then hangs where released, about 1440 up
  (rev/spell-effects.md "Whirlwind leftovers"); plants (not modelled).
- [ ] A whirlwind's end (rev/spell-effects.md "Whirlwind mechanics", dissipation corrected): ours is right to stay
  on the ground and shrink from the top; the original also draws every remaining segment 90 lower while dissipating
  (`Whirlwind::place`: `TOP − 90` from the first dissipating turn), and the core comment on `DISSIPATE` can drop
  its "reported" caveat.
- [ ] Alpha colours (rev/spell-art.md "Alpha tables and colour classes"): every alpha effect, the whirlwind
  included, goes through the level's `al0-X` (cream); `data/alpha.dat`'s gold is a fallback the game builds when
  it cannot find the file (it happened in the Wine rig). Switch `whirlwind.rs` to `blend::AlphaTable` like
  `units/dust.rs` and `units/markers.rs`; apply each draw class's default colour class and the funnel/dust
  overrides by ground (brown over land, cyan-grey over sea).
## Ghost Army
- [ ] With an install, the mist burst's and the ghost's flash sprites (ours: 20 puffs of `units/dust.rs`, where the
  original scatters 81; its flash is the one lightning's bolt also uses, 0.67 s).
## Convert
- [ ] The converted person gets a new id in the original (ours keeps the wildman's; also the site levelling's).

## Angel of Death
- [ ] Spawn an angel from the other sources (spells.md "Angel of Death"): the totem gift's Angel of Death reward and
  trigger type 5; the spell, dev and the statue gift (effect 91) make one.
- [ ] Statue angel look: the glide pose frozen on key frame 112 while it is held and rising (`Phase::Statue`,
  `Phase::Rising`), rev/angel-of-death.md "Climb-out freeze".
- [ ] Visual guesses to confirm (rev/angel-of-death.md "Angel of Death flight pose, wing beat and dive"): the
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
  belongs to the statue angel, item above.)
- [ ] Mechanics not done (rev/angel-of-death.md "Angel of Death mechanics" and "Angel of Death: end, kills, rivals,
  buildings and flight constants"): its roar (sound, smoke from the mouth); its shadow growing and 2 smoke puffs a turn as
  it appears, the shadow shattering as it goes in its blast; spinning 16 turns when a whirlwind hits it; a panicked
  vehicle driver setting its vehicle off towards its last destination (a balloon near it unloading the driver).
- [ ] Angel of Death's victim drawn at the mesh's mouth point 46 world units lower, never under the ground
  (rev/angel-of-death.md state 40), not `units::HANG` (ours, 0.25 cells at the units' scale); check it with
  `AOD=x,z` shots.
- [ ] Angel of Death's spark globe (`angel_meteor.rs`, rev/angel-of-death.md "Opening cast: the spark globe"):
  42 sparks spawned at once on the meteor's first turn, 6 rings of latitude × 7, on a globe of radius 512
  (half that in height) centred on the falling meteor, the globe turning 64/2048 a turn; when the meteor goes
  (the turn after the ripple starts) each flies off on its own random heading and arcs down. Ours: 36 sparks
  born one by one along the fall.
- [ ] Ground fire lengths and sources (rev/fire.md "Ground fire, ignited trees, and a burning building's flame",
  "Blast's own cast chain"): `ground_fire::TICKS` (9, a guess) becomes 24 turns for Lightning's strike and 22 for
  a Firestorm fireball's; a burn cell (Blast's, lava's...) with nothing flammable lights no fire (ours: a 9-turn
  one); a Firestorm fireball on land always lights its own, as ours.
