# Main menu art

The layers of the painted scene behind our main menu (`menu/scene.rs`), its logo and its icons, from the
`concept/ui/menu/prototype` folder of the artwork repository, where the picture was cut into layers
(`tools/cut_layers.py`). No original-game art.

- `*.webp`: the layers, all placed in the 1730 x 909 mock-up; copied unchanged.
- `logo.svg`, `icons/*.svg`: the prototype's logo and icons, in white; the game tints them. It reads the PNGs, baked by:

  ```
  for f in icons/*.svg; do rsvg-convert -w 64 -h 64 $f -o ${f%.svg}.png; done
  rsvg-convert -h 112 -a logo.svg -o logo.png
  ```
