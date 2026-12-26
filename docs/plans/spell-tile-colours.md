# Spell tiles: colour by state, not by theme

**Status (2026-12-26):** planned, nothing done yet. Next: step 1 below.

## Context
On our panel (`--no-original`, ui-and-editor.md "Spells tab"), a tile's fill is one of ten hand-picked theme colours
(`colour()`, `crates/game-client/src/hud/spells.rs`): fire, earth, mind... The icon and the name already say which spell
it is, so the colour adds little. A gift is grey, which reads as disabled although it is ready to cast.

Decision (user): few colours, each with a meaning, first of all a gift with limited uses against a learnt spell that
recharges. **Colour says what kind of spell it is, dimming says "not now".**

Only our panel changes: the original panel (`hud/original_spells.rs`) has its own look. No simulation or save change.
Out of scope: the spells' order (`OUR_ROWS`), shortcuts, tile sizes.

## The look
Exact values to be picked on renders.

| State (`Availability`) | Fill | Dots |
|---|---|---|
| Known, a charge ready | slate blue | blue loaded, amber gifted, hollows |
| Known, no charge | the same blue, dimmed, icon and name too | hollows |
| Unlimited | slate blue, badge `free` | all blue |
| Provided | amber, and a gift mark | amber per use left |
| Discoverable | dark with "?" (as now) | none |
| Hidden | faint empty slot (as now) | none |

- Learnt and gift must differ without colour too (colour-blind players): a gift mark in the badge's place, free on a
  `Provided` tile.
- The selected border is `GOLD` today, too close to amber: near-white and thicker or with a glow, and still distinct
  from the hovered border (`CREAM`).
- A dimmed tile stays clickable and hoverable, and its charge bar stays bright: it shows when the spell is back.
- A paused spell keeps its blue, its "paused" badge and its blinking bar; dimmed only when it has no charge.

## Steps
All in `hud/spells.rs` unless said otherwise.
- [ ] 1. View model (`tile_view`, pure): rename `TileStyle::Own` to `Learnt`; add `ready: bool` to `TileView` (false for
  a known spell without a charge); a known spell's gifted charges (`SpellSlot::gifted`, not shown on our tile today)
  as `Dot::Gift`, first as they are used first, then the loaded ones. Tests: ready or not, mixed dots, never
  more dots than charges when `gifted` is above `charges`.
- [ ] 2. Colours: named constants for the learnt and gift fills and dots; `tile_colors` takes the style, `ready` and
  hovered, no longer the kind; `colour()` removed; dimming applied to the icon and the name in `update_tiles`.
- [ ] 3. Gift mark and selected border.
- [ ] 4. Check on renders (`TAB=spells just shot out.png --no-original`; the demo loadout has every availability), at
  1280x720 and at a narrow `SHOT_RESOLUTION` (the bar shrunk to 0.6), with a spell selected and one without a charge
  (`just pilot` for the hover). Also in greyscale: learnt, gift and dimmed must still be told apart.
- [ ] 5. Docs, in the same commits: ui-and-editor.md "Spells tab" (the paragraph on dots, the state table), the doc
  comments of `TileStyle` and `Dot`, assets.md if the gift mark is a new icon. Then delete this plan.

## Open questions
- The gift mark: a small icon of ours (`assets/icons`) or a text badge like `free`?
- The Build tab: should its tiles take the same learnt blue, or stay slate? Left alone until the spells are judged.
