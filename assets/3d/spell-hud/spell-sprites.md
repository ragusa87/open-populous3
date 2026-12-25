How the spell icons are made ?

# ChatGPT

Create a table of 15 simple spell icons in a 5×3 grid. Use a hand-drawn, colored-pencil style with simple shapes, clean dark outlines, minimal shading, and a light background. Each icon should fit approximately 60×70 px and have a label.
Spells: Burn, Blast, Lightning, Whirlwind, Swarm, Invisibility, Hypnotism, Firestorm, GhostArmy, Erosion, Swamp, Land Bridge, Angel of Death, Earthquake, and Flatten.

# Claude
User asked to extract/redraw each sprite from a 15-icon sheet image (Burn, Blast, Lightning, Whirlwind, Swarm, Invisibility, Hypnotism, Firestorm, GhostArmy, Erosion, Swamp, Land Bridge, Angel of Death, Earthquake, Flatten) as SVG, not needing to be pixel-identical.

I generated 15 flat-style SVG icons via a Python script (using math for shapes like stars/spirals), saved them to /home/laurent/Downloads/pop/sprites/ as 01-burn.svg through 15-flatten.svg, each with a 100x100 viewBox, cream background square with dark border, and matching colors/shapes to the originals. Rendered a preview montage with rsvg-convert/montage to visually verify all 15 looked correct.

# Use

No longer shown by the game: `assets/icons/spells` replaced them.
