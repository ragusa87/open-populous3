# Buildings backlog

Open work on buildings, huts and training huts. Facts and traced behaviour: [buildings.md](../specs/buildings.md),
[huts-and-training.md](../specs/huts-and-training.md). Priority tier: 1 (see [TODO.md](../../TODO.md)).
Tick/remove an item in the commit that does it; add what you leave undone.

## Placing plans
- [ ] The guard post's own marks while its plan is held (rev/ui.md "Holding a building plan";
  [buildings.md "Blueprint"](../specs/buildings.md#blueprint)).
- [ ] Facing and footprints ([buildings.md "Blueprint"](../specs/buildings.md#blueprint)): facing per kind kept for
  the session, Space turns it (sound 0x26), world space. Footprints: huts/warrior/vault 3 x 3, tower/guard post 1, spy
  2 x 2, temple 3 x 4, firewarrior 4 x 4, boat hut 7 cells, balloon hut 17 cells; check ours against the shape masks
  (known off: our boat hut walls 3 or 6 cells depending on its facing).

## Construction
- [ ] Walls: a boat hut's jetty side stays open to boats, to check with vehicles ([buildings.md "Walking around buildings"](../specs/buildings.md#walking-around-buildings)).

## Drawing
- [ ] Our small hut is drawn smaller than its 3 x 3 footprint, so the ground it takes does not show. The original marks the
  3 x 3 with a fence (the user); ours needs a delimiter of its own too, then see whether other buildings do
  ([buildings.md "On screen"](../specs/buildings.md#on-screen-client-buildingsrs)).
- [ ] Generated kit: real per-part meshes revealed/hidden whole by `used / wood_cost` both ways instead of the
  height-sorted triangles; then damage/fire/rubble states, working-production animation, hut style variants and
  add-ons ([buildings.md "On screen"](../specs/buildings.md#on-screen-client-buildingsrs)).
- [ ] Site visuals: compare the part order and structure with the original; chimney position per hut model; busy look for kinds other than huts
  and towers; the door pile drawn as a stack.
- [ ] Building models (rev/buildings.md "Flattening jobs, levelling and plans"): the temple is the prayer hut
  in
  the tribe's colour; the guard post is the camp fire; reconversion has none (probably nothing drawn); wall and
  gate point at empty model slots.
- [ ] Building add-on, general 6/9 (same section): the level files' add-ons are skipped at load; a medium or large
  hut makes its own with chance 6/16 (one of objects 51-53 on a shape slot point, the hut's facing), built along
  with the hut, passed on when it grows, deleted with it. Draw it that way, not from the level files.

## Damage
- [ ] Attacking buildings (rev/combat.md "Burning, flooding, attacks and moving ground"): with an install,
  the faces of the stage lost flying off instead of the highest ones ([combat.md "Attacking a building"](../specs/combat.md)).
- [ ] [spec] Effect 83 boat hut repair (level 10): what it does ([buildings.md "The sunken island"](../specs/buildings.md#the-sunken-island-done-game_coresunken)).
- [ ] [spec] Uneven ground (rev/spell-effects.md "Terrain changes: what reacts"): the trace, and the CC0 docs of
  [Populous Ascension](https://github.com/Josh-Ascension/Populous_3_Ascension/blob/main/docs/engine/README.md), break a
  building when one footprint cell is more than 200 from the footprint's mean height; ours (`foundation.rs`) when its
  highest and lowest points are more than 200 apart, after a "live case" whose source is not recorded
  ([buildings.md](../specs/buildings.md) "Too-steep ground"). Which is it: re-read the check (what is averaged, which
  cells are compared), then try that case live: a temple with one point at 266, one at 64, the others 128.
- [ ] Sea-level leftovers: shore cells' sub-cell land masks (14 shapes), sea drawn at the ripple height everywhere,
  the land-locked sea-level point raised to 1, the boat hut pulling its footprint's water part to sea level (needs
  the shape table's water cells) ([buildings.md "Simulation"](../specs/buildings.md#simulation-done-game_corebuilding-view-only)).

## Huts, towers, training
- [ ] Check the hut door's pull ([huts-and-training.md rule 3](../specs/huts-and-training.md#rules)): on level 1 with no
  input the six braves at the reincarnation site stay out (user check, with an install); a brave idle by a hut's door
  goes in after 17 to 32 idle turns (also on a generated map, `just pilot`).
- [ ] Damage while a hut grows ([ours], unsure): the growing part takes damage first, then the hut falls back a size
  ([huts-and-training.md rule 6](../specs/huts-and-training.md#rules)).
