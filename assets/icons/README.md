# Spell and building icons, and marks

The panel's icons without the original files (`hud/spells.rs`, `hud/build.rs`): flat, one colour, black on transparent.
From the sheets of the artwork repository's `concept/ui/iconography` (`ui_icons_short_v06`,
`ui_icons_spells_ground_v01`), without their stone ring. No original-game art.

- Traced from the sheets with `potrace`: the spells but the eight below, `hut`, `campfire`.
- Drawn here, after that folder's rules: `magical-shield`, `land-bridge`, `bloodlust` and the other buildings,
  `marks/gift` and `marks/paused` (a spell tile's marks).
- Drawn here from plain shapes, to read at tile size: `convert` (a person turned round), `ghost-army` (three ghosts),
  `flatten` (a dashed hill pressed to a slab), `firestorm` (three falling fireballs), `armageddon` (crossed swords).

The game reads the PNGs, white so that it can tint them, baked at twice the size of a
tile's icon (larger ones shrink jagged, without mipmaps) by:

```
for f in {spells,buildings}/*.svg; do sed 's/<path /<path fill="#fff" /' $f | rsvg-convert -w 72 -h 72 -o ${f%.svg}.png; done
for f in marks/*.svg; do sed 's/<path /<path fill="#fff" /' $f | rsvg-convert -w 24 -h 24 -o ${f%.svg}.png; done
```
