# Porting pop3-rev's `docs/for-open-populous.md` backlog (archived)

**Archived 2026-12-17, read as history, not current state.** These five plans (tiers A-E) were split on
2026-11-06 and then stalled: each step is a docs port from the separate `pop3-rev` analysis repository, which is
spec-session work (AGENTS.md "Clean room"), not a coding session's. What was done: Tier A's §15 (construction
worker throttling, ported to rev/buildings.md, and its code follow-up landed: `work::fetch_budget`, buildings.md
"Building it"); §8 (preacher candidates, spy included) is in rev/preach.md; §13's vehicle-hut wood trips are in
todo/units.md "Vehicle huts". Everything else became a `[spec]` backlog item pointing back at its § of
`pop3-rev`'s file: todo/spells.md (§7 Angel of Death opening, §14 ground fire), todo/ui.md (§16/§17 camera, §1
pause and cheat toggles, Tier E's skip candidates), todo/units.md (§11 patrol points on buildings), todo/ai.md
(§6i-§6r native AI). Correction to the plans below: their "Delete this file once ..." lines no longer apply; the
"TODO.md" bullets they name are now in the per-topic `docs/todo/<slug>.md` files.

## Porting pop3-rev's `docs/for-open-populous.md` backlog — concrete corrections (Tier A)

Scratch (AGENTS.md "Plans"), not documentation. Source: `pop3-rev/docs/for-open-populous.md`'s own "Open-populous
propagation plan" section (updated 2026-11-04, extended through its own §17 as of 2026-11-06). Split out of the
combined `for-open-populous-port.md` plan into per-tier files on 2026-11-06 so each can be picked up independently;
this file carries former Tier A.

**Working method per item**: read the referenced `pop3-rev/docs/for-open-populous.md` section (§N) in full first —
this plan only carries pointers and this-repo-side triage notes, not the findings themselves, to avoid a second
copy to keep in sync. Use the `original-game-spec` skill's "Updating TODO.md and our specs" conventions: rewrite
the affected TODO.md bullet(s) with the concrete rule plus a pointer to the matching `rev/README.md`
section (never a raw address outside that file), fix any spec prose the finding corrects, keep addresses/offsets
confined to `rev/README.md`. Only once an item is actually ported, go back to `pop3-rev`'s
`docs/for-open-populous.md` and trim that bullet (and, once a whole numbered section is absorbed, that section
too) — its own AGENTS.md reserves that trim for "a future session that DOES have open-populous attached," which
is what each of these sessions now is. Tick an item below `[x]` once trimmed on the pop3-rev side, don't just tick
it once the open-populous side is written.

Delete this file once all items below are ported and trimmed.

### Triage notes (2026-11-06) — don't trust the queue file's status claims without checking

- **§13 (vehicle-hut wood rate) has an exact, already-flagged landing spot**: `docs/specs/vehicles.md` "Vehicle
  huts", the `LAUNCH_WORK` bullet, already says the real mechanism "may just be wood delivery alone, same
  primitive as ordinary construction, not an added per-crew-member work timer" — §13 confirms exactly that and
  gives the real throttle rule. `TODO.md`'s own "Vehicle huts" bullet is the matching TODO entry.
- **§15 (construction worker throttling) has an exact landing spot too**: `TODO.md`'s "Construction pace" bullet
  already names the same controller function as "not fully closed" for exactly the worker-cap question §15
  answers (`max(1, floor(assigned/2))`, no separate per-kind cap enforced there) — this is a precise fill-in, not
  new ground.
- **§8/§9 (preacher conversion) land on `TODO.md`'s existing "Caution for whoever next touches `sermon.rs`'s own
  target eligibility" bullet** — §8 settles exactly the contradiction that bullet flags (plus adds spy as an
  eligible target, a small addition beyond what the bullet asks). §9's range/capacity/visual facts are new
  ground alongside it, not a correction.
- **§7 Angel of Death is NOT as stale as the propagation plan's top-line bullet claims.** The "Known starting
  condition" warning (an earlier session's edits were lost to an uncommitted-working-tree reset) is for real, but
  checking `rev/README.md`'s current "Angel of Death mechanics" section shows most of the *later*
  follow-up findings already survived somehow (the 3D-mesh companion object, its pose-blend ramp, the
  angel-vs-angel pure stat exchange, the per-type stat table, the firewarrior-damage/Whirlwind-immunity
  re-checks) — only the *opening cast sequence* is the old, pre-correction text: it says **36** spark particles
  where §7 corrects this to **42, in 6 groups of 7**, and is missing §7's framing that nothing is drawn at all
  for a beat after casting (two sounds only) before the invisible object starts falling. So this is a **targeted
  edit to one paragraph**, not the "wholesale rewrite" the propagation plan assumes — re-read §7 and the current
  section side by side before touching it, the diff is smaller than advertised.
- **Didn't individually re-verify §14** (ground-fire duration) against the current state — treat the propagation
  plan's own target pointer as a starting point, not as independently confirmed stale/fresh here; the first step
  is re-reading the current target before writing anything.

### Suggested order (do first, fastest value — exact landing spots confirmed above)
1. [x] **§15** construction worker throttling + wood-delivery — ported to `rev/buildings.md` "Building
   construction and wear" and `../todo/buildings.md` "Construction pace" (2026-11-06); trimmed from `pop3-rev`'s
   `docs/for-open-populous.md` (both the §15 section and its propagation-plan bullet). Left as a follow-up, not
   done here: `game-core`'s own `work.rs` wood-fetch throttle still differs from the now-confirmed exe rule
   (ours caps on missing pieces, the exe caps on half of assigned workers) — a behaviour change, out of scope for
   a docs-only port pass. The final "dropped pile -> site stock" hop also stays unresolved (needs a live memory
   check, not a docs fix).
2. **§13** vehicle-hut wood-delivery rate (`vehicles.md` "Vehicle huts", `../todo/units.md` "Vehicle huts") — same,
   replaces the `LAUNCH_WORK` guess outright.
3. **§8 + §9** preacher-conversion eligibility and sermon residue (`sermon.rs`'s spec coverage, `TODO.md`'s
   sermon-eligibility caution) — settles a flagged contradiction, adds range/capacity/visual facts.
4. **§7** Angel of Death — targeted edit only (particle count 36→42/"6 groups of 7", the "nothing drawn for a
   beat" opening beat): re-diff against the current section first per the triage note above, don't
   blanket-replace.
5. **§14** ground-fire duration (firestorm/lightning split, new companion fire-patch mechanic) — re-read
   `TODO.md`'s current "Earthquake and Firestorm" bullet first (not independently re-checked above) before
   editing; `tree::BURN_TICKS` stays an open guess either way.

## Porting pop3-rev's `docs/for-open-populous.md` backlog — camera (Tier B)

Scratch (AGENTS.md "Plans"), not documentation. Source: `pop3-rev/docs/for-open-populous.md`'s own "Open-populous
propagation plan" section (updated 2026-11-04, extended through its own §17 as of 2026-11-06). Split out of the
combined `for-open-populous-port.md` plan into per-tier files on 2026-11-06 so each can be picked up independently;
this file carries former Tier B.

**Working method per item**: read the referenced `pop3-rev/docs/for-open-populous.md` section (§N) in full first —
this plan only carries pointers and this-repo-side triage notes, not the findings themselves, to avoid a second
copy to keep in sync. Use the `original-game-spec` skill's "Updating TODO.md and our specs" conventions: rewrite
the affected TODO.md bullet(s) with the concrete rule plus a pointer to the matching `rev/README.md`
section (never a raw address outside that file), fix any spec prose the finding corrects, keep addresses/offsets
confined to `rev/README.md`. Only once an item is actually ported, go back to `pop3-rev`'s
`docs/for-open-populous.md` and trim that bullet (and, once a whole numbered section is absorbed, that section
too) — its own AGENTS.md reserves that trim for "a future session that DOES have open-populous attached," which
is what each of these sessions now is. Tick an item below `[x]` once trimmed on the pop3-rev side, don't just tick
it once the open-populous side is written.

Delete this file once all items below are ported and trimmed.

### Triage notes (2026-11-06)

- **§16/§17 (camera) both have an exact landing spot**: `TODO.md`'s camera block already carries the exact two
  open notes these resolve — the zoom-80-100 `KNOTS` extrapolation hedge (§16) and the "`origin_x` has an
  unexplained constant ~50px offset, not yet resolved" line (§17). Both are small, surgical edits once confirmed.

### Suggested order (statically resolved, low gameplay risk, quick once picked up)
1. **§17** screen-origin X/Y asymmetry — removes the "~50px offset not yet resolved" hedge in `TODO.md`'s camera
   block.
2. **§16** camera zoom-preset index — removes/narrows the zoom-80-100 `KNOTS` extrapolation hedge in the same
   block; the concrete implication (3 reachable sub-presets per resolution row, readable off static data) may be
   worth a `TODO.md` note even if no code changes yet.

### Note for Tier E overlap
Before closing out the skip-candidates tier (Tier E, below, former Tier E — camera
zoom-stepper commands), check for overlap with the camera work done here first.

## Porting pop3-rev's `docs/for-open-populous.md` backlog — judgment calls (Tier C)

Scratch (AGENTS.md "Plans"), not documentation. Source: `pop3-rev/docs/for-open-populous.md`'s own "Open-populous
propagation plan" section (updated 2026-11-04, extended through its own §17 as of 2026-11-06). Split out of the
combined `for-open-populous-port.md` plan into per-tier files on 2026-11-06 so each can be picked up independently;
this file carries former Tier C.

**Working method per item**: read the referenced `pop3-rev/docs/for-open-populous.md` section (§N) in full first —
this plan only carries pointers and this-repo-side triage notes, not the findings themselves, to avoid a second
copy to keep in sync. Use the `original-game-spec` skill's "Updating TODO.md and our specs" conventions: rewrite
the affected TODO.md bullet(s) with the concrete rule plus a pointer to the matching `rev/README.md`
section (never a raw address outside that file), fix any spec prose the finding corrects, keep addresses/offsets
confined to `rev/README.md`. Only once an item is actually ported, go back to `pop3-rev`'s
`docs/for-open-populous.md` and trim that bullet (and, once a whole numbered section is absorbed, that section
too) — its own AGENTS.md reserves that trim for "a future session that DOES have open-populous attached," which
is what each of these sessions now is. Tick an item below `[x]` once trimmed on the pop3-rev side, don't just tick
it once the open-populous side is written.

Delete this file once all items below are ported and trimmed.

### Triage notes (2026-11-06)

- **§11 (patrol attack-type point vs. buildings) lands on `units.md`'s own open "Open gap" line** about whether
  an attack-type patrol point can ever target a building — already phrased as an open question there, §11
  answers the engine-capability half only (confirmed yes) and explicitly leaves the UI-exposure half open; don't
  over-port.
- **Didn't individually re-verify §1** (pause/game-speed/cheat console) against `game_speed.rs` and whatever
  pause exists — treat the propagation plan's own target pointer as a starting point, not as independently
  confirmed stale/fresh here; the first step is re-reading the current target before writing anything.

### Items (not pure fill-ins — need a decision, not just a transcription)
1. **§1** pause/game-speed/hidden cheat console — compare against `game_speed.rs` and whatever pause exists;
   decide whether the game-speed multiplier is worth a debug/turbo mode, and whether any of "Computer Player
   off"/"Fog of war"/"Autocast spell" are worth their own debug toggles (the console itself: skip).
2. **§11** patrol attack-type points vs. buildings — confirm engine-capability note lands correctly on
   `units.md`'s existing open-gap line without overstating it as "the original UI lets players do this."

## Porting pop3-rev's `docs/for-open-populous.md` backlog — native AI (Tier D)

Scratch (AGENTS.md "Plans"), not documentation. Source: `pop3-rev/docs/for-open-populous.md`'s own "Open-populous
propagation plan" section (updated 2026-11-04, extended through its own §17 as of 2026-11-06). Split out of the
combined `for-open-populous-port.md` plan into per-tier files on 2026-11-06 so each can be picked up independently;
this file carries former Tier D, the bulk of what's left.

**Working method per item**: read the referenced `pop3-rev/docs/for-open-populous.md` section (§N) in full first —
this plan only carries pointers and this-repo-side triage notes, not the findings themselves, to avoid a second
copy to keep in sync. Use the `original-game-spec` skill's "Updating TODO.md and our specs" conventions: rewrite
the affected TODO.md bullet(s) with the concrete rule plus a pointer to the matching `rev/README.md`
section (never a raw address outside that file), fix any spec prose the finding corrects, keep addresses/offsets
confined to `rev/README.md`. Only once an item is actually ported, go back to `pop3-rev`'s
`docs/for-open-populous.md` and trim that bullet (and, once a whole numbered section is absorbed, that section
too) — its own AGENTS.md reserves that trim for "a future session that DOES have open-populous attached," which
is what each of these sessions now is. Tick an item below `[x]` once trimmed on the pop3-rev side, don't just tick
it once the open-populous side is written.

Delete this file once all items below are ported and trimmed. Given the size of this tier, this is also a
candidate to archive into `docs/archived-plans/` if it stalls mid-way with real investigation behind a sub-item
(AGENTS.md "Plans"), rather than just deleting partial notes.

### Triage notes (2026-11-06) — don't trust the queue file's status claims without checking

- **§6 base findings (the `EVERY n m` phase formula, `GIVE_UP_AND_SULK`'s real "force success" flag, the
  `ATTACK`-is-the-same-task-queue-as-native-AI finding) already survived into `ai-scripts.md`** — confirmed
  present and matching. The risk the "Known starting condition" warning describes is real but narrower than it
  sounds: it's **§6i through §6r specifically** (and §7, handled in Tier A, above) that did
  not survive, not the whole of §6. Confirmed still-open/stale in this repo: `SET_ATTACK_VARIABLE` is still an
  unresolved "(?)" in `ai-scripts.md` and `TODO.md`; `PUT_PERSON_IN_DT` is still documented as a flat one-shot
  teleport with no mechanism; `TODO.md`'s worker-assignment note still says "idle braves in id order" (§6k says
  this is wrong — real assignment is nearest-eligible-candidate, and flags this as a likely **code** change, not
  just a doc fix).
- **Didn't individually re-verify** §6l/m/n/o/p/q/r's exact current wording beyond the spot checks above — treat
  the propagation plan's own target pointers for those as a starting point, not as independently confirmed
  stale/fresh here; the first step of each item below is re-reading the current target before writing anything.

### Items
`SET_ATTACK_VARIABLE` (§6j), worker selection — **flag for a coding session, not just docs** (§6k), `ATTACK`'s
gather/regroup state machine (§6l), guard/patrol groups never walk (§6m), `PUT_PERSON_IN_DT`'s real tower-resolve
chain (§6n), task 2 shaman autonomous Convert (§6o), task 19 vehicle readiness/loading (§6p), task 27 firewarrior
vehicle coordinator (§6q), the vehicle-attack loop closing §6j's addendum (§6r). All target `ai-scripts.md` and/or
`open-populous`'s native-AI docs plus `TODO.md`; several (§6o/p/q) are "new ground to add," not corrections, so
don't go looking for an existing wrong statement to replace. Do this as one focused pass once picked up.

### Open questions this plan surfaces but doesn't answer
- Does §6k's worker-selection fix require an actual `game_core` code change, or can it land as a doc correction
  pending a later coding session? (The source file itself flags this as likely code, not just docs.)
- Is `ai-scripts.md`'s "Native AI" section structured to take nine more sub-findings (§6l-r) without becoming
  unwieldy, or does it need its own sub-headings first?

## Porting pop3-rev's `docs/for-open-populous.md` backlog — skip candidates (Tier E)

Scratch (AGENTS.md "Plans"), not documentation. Source: `pop3-rev/docs/for-open-populous.md`'s own "Open-populous
propagation plan" section (updated 2026-11-04, extended through its own §17 as of 2026-11-06) — §§2-5 of that
source file are not in its own propagation plan at all. Split out of the combined `for-open-populous-port.md` plan
into per-tier files on 2026-11-06 so each can be picked up independently; this file carries former Tier E.

**Working method per item**: read the referenced `pop3-rev/docs/for-open-populous.md` section (§N) in full first —
this plan only carries pointers and this-repo-side triage notes, not the findings themselves, to avoid a second
copy to keep in sync. Use the `original-game-spec` skill's "Updating TODO.md and our specs" conventions: rewrite
the affected TODO.md bullet(s) with the concrete rule plus a pointer to the matching `rev/README.md`
section (never a raw address outside that file), fix any spec prose the finding corrects, keep addresses/offsets
confined to `rev/README.md`. Only once an item is actually ported, go back to `pop3-rev`'s
`docs/for-open-populous.md` and trim that bullet (and, once a whole numbered section is absorbed, that section
too) — its own AGENTS.md reserves that trim for "a future session that DOES have open-populous attached," which
is what each of these sessions now is. Tick an item below `[x]` once trimmed on the pop3-rev side, don't just tick
it once the open-populous side is written.

Delete this file once the items below are closed out (ported, or noted as intentionally skipped) and trimmed.

### Items
Notification clear/dismiss-all, the UI-state debug bitmask, the camera zoom-stepper commands (check for overlap
with the camera work in Tier B, above before assuming still relevant), and the rest of the BYRNE
cheat cluster. Lowest priority; `pop3-rev`'s own file already frames these as "probably skip, confirm first" — a
quick pass to note each as "intentionally not implemented" (or genuinely port the one or two that turn out real)
closes them out, but nothing here blocks on it.
