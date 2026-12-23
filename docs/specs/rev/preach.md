# Preaching and conversion

Part of the original engine analysis ([index](README.md)).

### Preacher conversion ("soul convert") [exe, measured]
**Correction this session, replacing the previous model below almost entirely**: the earlier draft assumed a
struck preachee passed through person state 3 ("struck") before reaching state 23 (the conversion roll), and that
state 24 was conversion's own "building occupant" variant. Both are now disproven by direct, independent reads:
state 3 is `0x4D5CF0`, which is reached only from the universal life-step (`0x4D43A0`, life ≤ 0) and is ordinary
**death** (the spirit-rise controller every death gets, not preach-specific - see "Combat"'s own 10/0xC row, which
needs the same correction); state 24 is `0x4D8E40`, confirmed this session (exhaustive search for every literal
"set state to 24" in the exe) to be **Whirlwind's own lift state and nothing else** ("Whirlwind mechanics"). State
23 is entered directly, with no state-3 step in between, by a dedicated scan function - traced this session.
```text
preacher_strike_scan (0x43ABF0), fn(striker, radius_byte, out_angle_ptr) -> bool found, called from
  order_building_approach (0x43A4D0) on an RNG-roll success (same substate-4 roll "Auto-attack" already documents,
  odds table 0x59DF44 by type) - and order_building_approach is NOT preacher-specific: it is the shared handler
  for order kinds 17, 31 AND 32 alike, with no attacker-type branch anywhere in it (re-verified this session)
  kind 32 "preach here" (corrected 2026-12-08: issued at the preacher's own position, not a building visit):
  issued only by preacher_auto_scan, which DOES check
    `self.type == 4` explicitly before considering it - this one IS preacher-exclusive
  kind 31 is NOT the disguise command - **correction, a later session**: the earlier draft of this row attributed
    its issuance to 0x4D6F90; that function is unrelated (person state 17's own on-enter handler, never calling
    `order_set` at all). Disguise itself turns out to be a wholly separate mechanism from this whole kind
    17/31/32 strike-scan family - see "Spy disguise and infiltration" for the real one (`0x4DE760` and friends).
    Kind 31 itself still exists and still shares this handler and strike scan with 17/32; what issues kind 31
    specifically, and under what name/purpose, is open again (not re-derived this session).
  kind 17: issued by 0x43B790, itself called from an untraced per-tribe/per-candidate dispatcher (0x4CE2C0 - now
    partly traced, see "Spy disguise and infiltration" for its SPY branch; its preacher branch, which issues kind
    17 here, is still untraced), AND (as kind 17's own default, see 0x4DEFF0) by a preacher-gated function reached
    from `init_unit_class_1` (0x4D2740, a per-new-state hook, dispatch key not fully traced) - neither issuer's
    own trigger condition was pinned down this session
  scans an expanding square of cells around the striker (same per-cell "other object" list "Terrain land
    colour"'s shadow code also walks) for a class-1 (person) candidate passing every one of:
    a per-type table (0x5A7090 byte+0, stride 50/type, bit 0x20) - **correction, a later session: read three
      independent ways directly from the exe (a raw file read, `objdump -s`, `od`), all agreeing**: set for
      brave/warrior/spy/firewarrior, CLEAR for wildman/preacher/shaman/angel - the OPPOSITE of this row's own
      earlier claim (preacher/firewarrior only), which did not survive a cross-checked re-read. So the scan's
      real targets are ordinary followers plus firewarrior, never preacher/shaman/angel/wildman - consistent
      with, not a contradiction of, this conversion model (any ordinary follower, never a preacher/shaman)
    not the striker's own tribe; a per-state table (0x5A6F79, stride 5/state, bit 0x20); a tribe-relations
      bitmask (table 0x9608B6, by striker tribe then candidate tribe) unless either tribe is 0xFF or they match;
      candidate +0x16 bit 0x8 clear; candidate +0x9F == 0 (not already claimed by another striker); a
      disguise-aware tribe-match check (0x4DE7B0 - corrects this row's own earlier "mutual shield check" guess:
      it is the same spy-disguise-aware "does this count as tribe X" test "Spy disguise and infiltration"
      documents, applied here to exclude a candidate - genuine same-tribe or a settled disguised spy posing as
      one - that already counts as the striker's own tribe); candidate +0xE bit 0x10 clear (not already being
      removed)
  first candidate to pass: **struck immediately** - set candidate state to 23 (0x4D83B0), seed candidate +0x89
    with the striker's own id (the "who's affecting me" reference read back below); if the candidate's own tribe
    is 0 (the human player) also raises a camera-alert marker (global flag 0x89DB05 bit 0x80000000, position word
    0x98CECC); notifies both tribes (0x431EA0, mode 2 - mode 1 is a fight starting, "Combat")
  after a strike (the scan returned found), the sermon handler 0x43A4D0 sets the striker's +0x76 bit 0x40 and
    calls break_invisibility 0x4DA170 on the STRIKER (its own unit argument): an invisible preacher shows
    itself on each strike, not when the sermon starts; the scan never reads the candidate's invisibility bit
    (+0x10 bit 0x1000), so an invisible listener can be struck and stays invisible
  no candidate struck, kind 32 specifically, and the wait timer (+0x70) exceeds 32 turns: calls 0x43AEC0 (a
    sibling scan) which instead REVERTS any OTHER nearby person already in state 23 back to its default state -
    a stuck-roll cleanup, plausibly for when the original striker died or walked off mid-roll

state 23 (0x4D83B0), the candidate while a roll is in progress; `+0x89` the striker, `+0x70` the timer:
  abort (idle) if the striker is gone, or not carrying out an order (state != 0xA/10) and not in state 0x21/33
    (**correction, separate session, now fully confirmed against live play**: this is NOT "itself preaching" as
    previously guessed - it is a unit whose walk got physically BLOCKED by terrain its own type can't climb
    (user-observed: a unit visibly halts arms-up on a slope, then starts losing life after a while - matches
    exactly). The real trigger: the generic movement-step helper (0x4EA920, used for ordinary walking everywhere,
    not preach-specific) calls a blocked-step check (0x4EA970, almost certainly the per-type `WALK_ALT_DIFF2`
    terrain-height-difference test) and sets a flag (`unit+0x13` bit 0x10) when a step can't go through;
    `order_execute`'s own shared tail reads that exact flag and transitions the unit straight into state 33 instead
    of continuing its order. State 33's own per-turn body then runs a tribe-scaled grace timer before periodic life
    loss kicks in (56 every 8 ticks), while trying up to 8 waypoints to find a way out - see person_states.tsv's own
    state-33 row for the full trace. The precondition most likely just means "carrying out an order (10), including
    this transient blocked-by-terrain state (33) it can momentarily fall into mid-approach" - the striker doesn't
    need to be doing anything preach-specific to pass this check, just not idle or busy elsewhere); **then
    independently requires the striker's own active
    command-group kind to be
    0x11/0x1F/0x20 (17/31/32)** - confirmed this session to be the exact same three kinds preacher_strike_scan's
    own caller handles, with no person-type check anywhere in this function either. **Re-read in full this
    session** (chasing `0x43AEC0`, see below): the striker's "active command-group kind" is resolved as the
    primary group reference at striker `+0x9B` if nonzero, else a secondary-group array at striker `+0x8B`
    indexed by a byte at striker `+0xA6` (the same `+0x8B` slot the command-group assign helper, `0x436D00`,
    documents as its own "primary or `+0x8B` slot" choice). Also requires striker `+0x5F == 0` - this is not an
    unidentified field, it is the striker's own WALK SPEED (already in "Unit record": "walk speed `+0x5F`") -
    i.e. **the striker must be standing completely still** for a roll to even be attempted, matching the
    in-game picture of a preacher stopping in place to preach rather than converting on the move.
  every turn: timer -= 1
  timer < 0, OR the candidate's own tribe has the "no breeding" flag (tribe +0x941 bit 6: set for, at least,
    wildmen) which forces a roll every turn regardless of the timer:
    (the timer was armed when the candidate entered state 23: PREACHEE_CONV_FREQ halved, or the full FREQ when
      the tutorial flag 0x89C668 & 0x4 is set, jittered by the pop3 PRNG by ± FREQ/16 turns; FREQ is 200 from the
      shipped constant.dat, the exe's built-in 500 is overwritten at load - measured 2026-12-05, see below)
    roll: success if rng() % PREACHEE_CONV_CHANCE (constant.dat 3, exe built-in 5) == 1, or the tutorial flag
      0x89C668 & 0x4 is set, or the candidate's tribe has the bit-6 "no breeding" flag (both make every roll
      succeed)
    roll failed → rearm the timer at the full PREACHEE_CONV_FREQ ± FREQ/16 (never halved), and continue running
      the sermon's own "being preached to" animation sequence below (0x4D880A) - **this never escalates to combat**,
      see "The sermon's candidate sub-state (0-6)" just below
    roll succeeded:
      the striker's tribe is at its population cap (tribe +0x89DAE5 array >= 200, "Village growth") and the
        candidate's tribe does not have the bit-6 flag → nothing happens this turn, try again later
      else → (corrected 2026-12-08: this push is a creation-parameter record, not a visual; see "Sermon and
        wildmen timings") queue a trailing visual (particle list, the shared creation-parameter queue) at the
        candidate's position; spawn a person of the candidate's own type in the striker's tribe, at the candidate's
        position,
        with a random short-range offset and a movement-profile-scaled random speed; copy the striker's facing
        bits; play a sound (0x48A050(striker, 5, 0)); spawn a class 7 type 0x3A ("soul") effect at the striker's
        position and link it to the new person (`+0x72` = the new person's id, presumably so the effect's own
        per-turn routine flies the sprite from the striker to the new body - not traced)
      destroy the candidate (0x4D4B50) either way once a roll has succeeded this check
```
#### The sermon's candidate sub-state (0-6) [exe]
Every tick that does not end this check in a successful roll (whether the timer hasn't expired yet this tick, or
it has and the roll itself failed), `0x4D83B0` falls through to `0x4D880A`, which re-arms the timer (above) then
runs a SEPARATE 0-6 sub-state byte on the candidate (own field, independent of person state 23 itself) that
choreographs the visible "being preached to" sequence - confirmed this session to never include any order-set,
attack call or fight-related state write anywhere in it:
```text
0: walk to a spot near the striker (direction from the wrapped striker-candidate delta; on failure, falls back to
   the candidate's own per-type default animation and stays at 0) → 1
1: rhythm gate, runs only on even ticks (`+0x2E` bit 0, the ordinary `class_counter` field, NOT a disturbance
   flag - see the correction below); on a tick it runs: wait for arrival within 112 units on both axes, then
   snap into position facing the striker and spawn a placement visual, or reset to 0 to retry the approach calc
2: compute and lock a facing angle toward the striker (`+0x57`); hold still → 3 (same tick)
3: rhythm gate, runs only once every 16 ticks (`+0x2E & 0xF == 0`), AND a 50% RNG coin flip within that tick;
   on pass, start a per-type "listening" animation and arm a countdown → 4
4: wait out the countdown; once it expires, start a second per-type animation and spawn a looping burst of
   small visual-effect objects at the candidate's own position (one every few ticks, via the SAME alloc_unit
   the conversion success path itself uses) → 5
5: steady "just keep listening" loop (literally the function's own do-nothing tail) - unblocked only by the
   independent roll above eventually succeeding (conversion), or state 23 being left some other way
6: rhythm gate, runs only on even ticks (same `+0x2E` bit 0 as sub-state 1); once arrival/settle conditions are
   met, finishes cell-placement bookkeeping and reverts the candidate to its per-type DEFAULT behaviour state
   (table 0x5A7064, the same per-type fallback table every other "done" state in this codebase uses) - this is
   also exactly what happens at every other exit from `0x4D83B0` (striker gone, busy fighting, or no longer
   running an order kind 17/31/32 approach): a plain revert to ordinary behaviour, never a forced attack order
```
**Correction, confirmed live this session (`preachwatch5.py`, `DIAG8.TXT`, ~760 turns of logged activity, 70+
sermons watched end to end)**: candidate `+0x2E` bits 0-3, which an earlier read of this session called an
"interrupted" flag that aborts the sub-state machine for a tick when set, is NOT a disturbance flag at all - it
is the ordinary per-unit `class_counter` field already documented elsewhere in this doc ("Unit record", `+0x2E`,
"+1 per turn for every unit whose state is not 0"). Live proof: watching it on every tracked candidate, every
"cleared" reading is exactly 0 and every "set" reading is exactly 1, the gap from clear to the next set is
ALWAYS exactly 1 turn, and the gap between consecutive sets is 16 turns in 309 of 330 measured cases (the rest
are small multiples of 16, from gaps while a candidate wasn't being tracked) - textbook evidence of a counter
that increments by 1 every turn and wraps mod 16, not a flag that toggles in response to an event. So
`test [candidate+0x2E],0x1`/`0xF` in sub-states 1/3/6 are plain **rhythm gates** (run this step only every 2, or
every 16, ticks), the exact same `class_counter & mask == 0` idiom "Auto-attack" and others already document -
there is no disturbance-detection mechanism inside this sub-state machine at all.

**Settles a long-open question: a failed conversion roll never falls back to melee combat against the striker**
[game, the user's own account re-tested against this trace: "if the preaching doesn't pass it's then close range"
is NOT what the code does]. Nowhere in this sub-state machine, nor in any of `0x4D83B0`'s other exits, is there a
call into the order system or a write of a combat-related state; every exit is either a no-op/retry, a further
choreography step, or a revert to the candidate's own ordinary default behaviour. This matches two independently
traced facts elsewhere in this doc: `0x51D0B0` (firewarrior/angel ranged scan) and `0x4DB980` (Angel of Death's
hunting AI) both explicitly SKIP any candidate currently in state 23 from their own targeting - state 23 reads as
structurally excluded from THEIR combat consideration, not a gateway into it.

**However, live data shows state 23 is NOT a blanket combat immunity**: of 71 sermons that ended during the
`DIAG8.TXT` capture, 8 ended in a direct transition to person **state 29 (pre-fight)** and 1 to **state 3
(death)** - the candidate was pulled straight out of state 23 into ordinary melee or killed outright, with no
state-10 "default" step in between. The remaining 46 reverted to the ordinary default (state 10) and 8 vanished
entirely (conversion success, see "Numbers confirmed live" below). **This resolves the open question below about
`0x51C4C0`** (the generic attacker-eligibility path used by anyone except a preacher or firewarrior): unlike
`0x51D0B0`, it does NOT exclude state-23 candidates - an ordinary brave/warrior/spy/shaman attacker can engage a
mid-sermon candidate directly, dropping it out of state 23 into pre-fight. This is very likely the real mechanism
behind the user's original account ("if the preaching doesn't pass it's then close range combat"): not the
*sermon's own failed roll* escalating to melee (confirmed false above), but a **third party attacking the
candidate while it's mid-sermon**, unrelated to whether any conversion roll on it is currently succeeding or
failing.

**Numbers confirmed live**: all 8 conversions (candidate vanished, not reverted) happened at exactly `timer == -1`
(i.e. the very tick the resist timer crosses below 0 and a roll is attempted), independent of the candidate's own
sub-state - 7 of 8 from the steady sub-state 5 ("just keep listening") and 1 from sub-state 3 (a candidate stuck
retrying its listening-animation roll for ~100 turns) - confirming the success roll is entirely independent of
how far the 0-6 choreography has progressed, exactly as the static read above describes.

**`0x43AEC0` re-read in full this session, confirms the original description, does NOT just reset sub-state**:
it scans an expanding square of cells around the striker (same `0x8A03E4+0x6` cell-list convention as elsewhere)
for a DIFFERENT class-1 person whose own tribe differs from the striker's, type is not 4/7 (preacher/shaman), and
whose state is exactly 23 - i.e. exactly "some other stuck conversion-roll candidate nearby", matching the
existing description. On a match (after a guard call to `0x4E9B40`, not traced, and an "not already being
removed" `+0xE` bit-0x10 check): saves the candidate's current state into `+0x7D` (the SAME field "a fight/
pre-fight controller saves the state you had on entering" documents elsewhere, reused here too), then runs the
exact generic `set_state`-style sequence (`0x4ED6F0` remove-from-list, write the per-type default from table
0x5A7064 into `+0x2C`, `0x4ED640` re-add-to-list) - this is a full eviction from person state 23 to the
candidate's own ordinary default behaviour, byte for byte the same pattern `0x401B10` uses elsewhere. It never
touches `+0x2D` (the sub-state byte) directly at all.

This means the live-observed "sub-state resets back to 0 while still counted as state 23" (27 cases, mostly
several candidates under the same still-live striker) are NOT `0x43AEC0` resetting a sub-state in place - they
are most likely a full evict-by-`0x43AEC0`-then-immediately-re-struck-by-the-same-preacher's-own-scan cycle that
completes within a single turn: `preachwatch5.py` only samples once per turn boundary, so a candidate leaving
state 23 and re-entering it (sub-state 0) within that same turn is indistinguishable in the log from a plain
sub-state reset. This fits the data better than a hidden in-place reset: the SAME striker id is present before
and after in nearly every case, consistent with one preacher managing several claimed listeners and periodically
cycling a stuck one back out (via `0x43AEC0`) and a fresh one back in (via its own `preacher_strike_scan` pass
moments later), both inside one 83 ms turn.

- **Numbers, corrected 2026-12-05 [file, exe, measured]**: the shipped `levels/constant.dat` sets
  `PREACHEE_CONV_FREQ = 200` and `PREACHEE_CONV_CHANCE = 3` (its own comments describe the ± FREQ/16 jitter and
  the 1-in-CHANCE roll per FREQ); the exe's built-in 500 / 5 are only
  the pre-load defaults and never apply in play (read live: 200 / 3 at `0x5AA500`/`0x5AA504`). At 12 turns/s:
  - normal play: first roll 100 ± 6 turns (8.3 s) after the strike, then every 200 ± 12 turns (16.7 s), 1 in 3
    each: on average 3 rolls, about 500 turns (42 s) per conversion; instantly for a wildman or any other member
    of a "no breeding" tribe.
  - tutorial (`0x89C668 & 0x4`, set only by the tutorial / level 79 and level 54): the first timer is NOT halved
    (200 ± 12) but that first roll always succeeds - every listener converts exactly when its first timer runs out.
  - Measured live in the tutorial's preacher step (one preacher, three warriors, pop3-rev
    `mesurements/preach_tutorial.log`): all three were struck in the same 2 turns as the preacher stopped next to
    them, armed 187 / 192 / 208, and converted 189 / 194 / 210 turns later (timer + 2: one turn to reach -1, one
    for the new person to appear) - 15.8 to 17.5 s, the last 17.6 s after the preacher arrived. Each convert is a
    new id of the same type in the preacher's tribe, at the listener's spot.
  - So the tutorial is not "accelerated" beyond guaranteeing the roll; a reimplementation still on 500 / 250 / 5
    is about 4.5 times slower than real play on average (2 250 turns, 3 min 7 s per conversion) and ~11 times
    slower than the tutorial.
- A converted person keeps its original type (a converted warrior stays a warrior, in the striker's tribe), not
  the striker's own type.
- **Former "open contradiction", now RESOLVED [exe, measured]**: an earlier session read the per-type target
  table above (0x5A7090 bit 0x20) as "only enemy preachers and firewarriors can ever be struck into state 23",
  contradicting `combat.md`'s own `may_preach` rule (ordinary followers, never preachers/shamans, from the user's
  confirmed account of real play). A dedicated live watcher (`preachwatch4.py`, tracking GONE/NEW unit ids per
  turn by type/tribe/position rather than assuming a same-id tribe flip) caught 7 clean conversions during real
  play: every one an ORDINARY follower (type 2 brave or type 3 warrior), exact position match, tribe flipped
  (enemy → the converting preacher's tribe), type preserved, e.g. `turn 16722: GONE #1749 tr3 type2 pos=0xdc710723
  <-> NEW #1074 tr0 type2 pos=0xdc710723`. The previous write-up here called this "settled" in favour of
  preacher_strike_scan/state 23 and declared the table 0x5A7090 bit 0x20 reading "the wrong one" - **that
  conclusion is itself wrong, found by a later session that went back to re-verify it.** Two independent checks
  this session both confirm the ORIGINAL static reading, not the live-data override: (1) the raw table bytes at
  0x5A7090 were read directly from the exe again (stride 50, byte 0, bit 0x20) - set ONLY for type 4 (preacher)
  and type 6 (firewarrior), clear for every other type including 2 (brave) and 3 (warrior); (2) an exhaustive
  exe-wide search for every literal `mov BYTE PTR [reg+0x2C],0x17` (the only way to write person state 23) found
  exactly ONE site in the whole exe - `0x43AD67`, inside preacher_strike_scan itself, reached only after that same
  type-4/6-only gate. **State 23 is therefore provably unreachable for a type-2/3 person - the 7 GONE/NEW
  brave/warrior pairs in `diag6.txt` cannot have gone through preacher_strike_scan or 0x4D83B0 at all**, whatever
  they actually are. The kind-33 player-issued preach order was re-checked as the other candidate and ruled out
  too (see its own bullet below - it never calls `alloc_unit` anywhere in its body). So **neither of the two known
  preacher mechanisms can produce what `diag6.txt` recorded**, not settled by either preacher pathway found so far.

  **Resolved in the same session, by chasing the "separate mechanism" hypothesis**: the real cause is **Hypnotism**
  (shaman spell 7, "Per spell" above), not preaching at all - a completely different mechanism that happens to
  produce an outwardly identical kill-and-replace signature. Traced end to end: `process_hypnotism` (0x50EA60,
  Ghidra-named, not catalogued before this session) scans a radius-3 area 5 ticks after cast via the shared
  "nearest-N selector" (`0x515E30`, already catalogued only as "invisibility, shield, bloodlust, hypnotism" with no
  detail); its eligibility predicate (`0x50EAB0`) accepts any class-1 person **except type 7/8/1 (shaman, angel,
  wildman)** - i.e. ordinary followers of ANY type, exactly where preacher_strike_scan's type-4/6-only table
  excludes them; its action callback (`0x50EB00`) is the actual "person now belongs to a different tribe"
  primitive - kill via the same spirit-rise handoff, allocate a new person of the SAME type under the new tribe at
  the same position, copy life/max-life/carried wood across. This is a byte-for-byte match for every clause of
  this document's own pre-existing "Per spell" 7 entry ("the `HYPNO_NUM_PEOPLE` nearest persons of other tribes
  (not wildmen, shamans, angels) are recreated in the caster's tribe... then return... if their tribe is gone, they
  stay... ghosts are destroyed") - that entry was previously derived from file/constant analysis only; this session
  found the exe code implementing it and had simply never cross-referenced it against this section's own open
  contradiction. The "return" and "tribe gone" halves are `0x4D92B0` (already catalogued, but only as a 1-line
  guess before this session - see its own row): it re-fires the same kill-and-replace back to the person's
  original tribe once a per-new-record countdown (`+0xAC`, seeded from constant `0x5AA4F4`) expires, unless a
  per-tribe wipeout table (`0x89DB11`) shows the original tribe is gone, in which case the change is cancelled and
  stays permanent. **Bonus resolution**: `0x50EB00`'s own "ghosts are destroyed" branch tests `self+0x10` bit
  0x800 - the ALREADY-DOCUMENTED Ghost status (Unit record reference, "ghost +0x10 bit 0x800") - which is the exact
  same bit as the long-mysterious `candidate+0x11`/`striker+0x11` bit 0x8 this whole investigation kept running
  into without identifying (preacher_strike_scan bailing on a ghost striker; `0x4D4B50` spawning a special death
  effect for a dying ghost; `0x4D83B0`'s `0x4D850C` branch destroying a ghost candidate with no replacement) - all
  four are the same one rule ("a ghost has no real body to hand off"), not four separate mysteries.

  So: `combat.md`'s `may_preach` rule and the exe's type-4/6-only preacher candidate table were never actually in
  conflict - they describe two different spells (Hypnotism vs. the preacher's own conversion roll) that both
  happen to use the identical kill-and-replace idiom. `diag6.txt`'s 7 pairs were a Hypnotism cast (or several),
  not a sermon. The kill-and-replace mechanism itself (kill old record, allocate a new one under the new tribe at
  the same position, not an in-place tribe-byte flip) is shared code/idiom between the two spells, confirmed now
  from both sides. **A genuine implementation gap found along the way**: our own `hypnotism.rs`
  (`GameMap::change_owner`) does the tribe swap in place and resets health to FULL and carrying to 0, where the
  exe explicitly preserves the captured person's current life, max life and carried wood across the capture -
  flagged in TODO.md. **Bit 0x20's role no longer needs re-deriving**: the earlier suspicion that it "plausibly
  gates something equally unrelated to preach-targeting" only existed because the live data seemed to contradict
  it; now that the live data is explained by a different spell entirely (Hypnotism, above), there is no more reason
  to doubt the straightforward reading - bit 0x20 is exactly what it looks like, preacher_strike_scan's own
  candidate-eligibility gate (enemy preacher/firewarrior only). Read as a deliberate design split rather than a
  puzzle: the preacher's own subversion mechanic (kind 17/31/32, `preacher_strike_scan`) specifically targets an
  enemy's specialist defenders (preacher, firewarrior), while Hypnotism (a shaman spell, separate mana cost and
  cast) handles mass ordinary-follower capture - two different "join my tribe" tools for two different jobs, not
  one mechanic with an unreliable target table. This table is still not single-purpose in general: `fight_pick_slot`
  (`0x51DCC0`, "Fight") independently reads the SAME table's bit 0x40 for an unrelated purpose ("can this person
  type join a melee ring at all") - a different bit, a different per-type eligibility rule entirely, on the same
  50-byte-stride record.
- **Reopened, a later session: the table-0x5A7090-bit-0x20 reading above (preacher/firewarrior only) does NOT
  survive a more careful re-check, so the whole "two different spells, not one unreliable table" resolution just
  above rests on a byte read that was itself wrong.** `pop3-rev/docs/functions.tsv`'s own later session re-read
  the same table bytes three independent ways (a direct file read through the confirmed `.data` VMA/file-offset
  mapping, `objdump -s -j .data`, and `od -tx1` - all three agreeing, and the identical method independently
  reproducing this doc's own already-trusted `0x5A7076` building-damage-table values as a sanity check): byte 0 of
  the 50-byte stride is actually set for brave/warrior/**spy**/firewarrior and CLEAR for wildman/preacher/
  shaman/angel - the exact opposite of "preacher/firewarrior only" claimed above. The exhaustive single-call-site
  search for the literal state-23-setting instruction (`0x43AD67`, inside `preacher_strike_scan`, still the only
  place in the whole exe that writes state 23) is unaffected by this and still holds - state 23 genuinely has no
  other entry point - but what it actually proves is different: **`preacher_strike_scan` CAN strike an ordinary
  brave or warrior after all**, so it is a live candidate again for `diag6.txt`'s 7 GONE/NEW brave/warrior pairs,
  alongside Hypnotism. Whether that specific capture was one spell or the other (or both) is genuinely open again
  - a fresh live session correlating the capture's exact turns/positions against an actual Hypnotism cast (mana
  spent, `HYPNO_COUNT_X8` timer) would settle it; not attempted this session (no live access, static exe only).
  The Hypnotism mechanism itself (`0x50EA60`/`0x50EAB0`/`0x50EB00`, the ghost-bit unification, our own
  `change_owner` gap) stays correct and useful regardless of which spell produced this one capture - only the
  "therefore preacher_strike_scan is ruled out, and bit 0x20 needs no further doubt" framing is withdrawn.
- **Closed this session**: does preacher_strike_scan's candidate selection ever favour "whoever is currently
  attacking the striker", as opposed to pure proximity? No - re-read the whole scan loop (the expanding-square
  cell walk plus every per-candidate gate) specifically for this; nothing in it reads a candidate's own order,
  order target, or any "who's attacking me" back-reference. Selection is proximity (nearest eligible cell found
  first, radius capped by the caller's own `radius_byte` argument) plus the static eligibility gates already
  listed above, full stop - independent of whether the candidate is currently fighting someone else or not.
- Other open questions:
  - **Kind 17's own issuer traced, a later session**: `0x4CE2C0` is a per-tribe-member sweep (walks `tribe+0x881`'s
    linked list, the same convention `0x41CC20`/`0x4CB400` use), called from `0x4CCEB0` called from `0x4CB400`
    called from `maybe_ai_func_1` (0x4623E0, Ghidra's own guessed name) - **this whole chain looks like the computer
    AI's own per-tribe unit-management logic, not a player-facing or universal mechanic**. Per member: braves/
    warriors (and other types via a further unread branch) that pass a per-state eligibility check (table
    `0x5A6F79` bit 0x8) get an ordinary attack order (kind 19/0x13, via `0x43B540`); a PREACHER specifically
    (dispatched separately, `0x4CE43D`) gets kind 17 instead, gated by a per-unit flag (`+0x10` bit 0x40) and a
    resolved target position (`0x4F5770`, not traced) - reads as "go investigate/approach this position", a
    separate behaviour from the attack branch, not "attack" and not confirmed as "defend the building" either.
    `0x4DF0E0` ("preacher's extra check") gates whether a preacher instead falls through toward that SAME attack
    branch later in the same function. Still open: where the position/reference parameters threaded through this
    whole chain actually originate (an enemy sighting? an attacker reference?).
    **Resolved, a later session, tracing `maybe_ai_func_1` itself**: `maybe_ai_func_1` (0x4623E0) and its
    "decide a new goal" sibling (0x4625E0) are both called only from `process_tribe_2`'s own per-tribe turn
    processing (0x4615F0), and `process_tribe_2`'s own caller, `process_tribe_1` (0x461510, re-read this
    session), explicitly gates which per-tribe function runs on `tribe+0xC1F == 1` (the controller-type byte,
    see the Reference table and its own "Order kinds" subsection - 1 is computer/AI, 2 human, set once per
    tribe at level load by `clear_tribe`/0x42B660): a tribe with `0xC1F == 1` gets `process_tribe_2` (which
    ticks `maybe_ai_func_1`'s whole task-slot scheduler, 10 slots/tribe, 29 possible task types including this
    kind-17 dispatcher at task id 20); any other value (in practice 2, human) instead gets `0x4F6C20` directly
    as its ONLY per-turn work from this dispatcher, never `process_tribe_2`/the AI tick. (`0x4F6C20` itself, a
    per-building housekeeping pass unrelated to AI task slots, is not human-exclusive - `process_tribe_2` also
    calls it, near its own end, for the AI-tribe case; only the AI task-slot machinery above is gated.) **So
    a human-controlled tribe's preacher can never receive an unprompted kind-17 approach through this path at
    all** - it structurally only runs for computer-controlled tribes. A human player's preacher is left with kind 32
    via `preacher_auto_scan` (self-issued auto-attack/building-visit) only - **correction, a later session: kind
    31 is NOT the player's disguise command** (that attribution to `0x4D6F90` was wrong, see this section's own
    correction above and "Spy disguise and infiltration"), so what actually issues kind 31, and whether a human
    player's preacher ever receives it at all, is open again. `0x4CE2C0`'s own dispatch is itself also the AI's
    spy-tasking branch for a completely different purpose (arson, "Spy disguise and infiltration") - the same
    per-tribe-member sweep handles both, one case per person type. See `pop3-rev/docs/functions.tsv`'s rows for
    `0x461662`/`0x4623E0`/`0x4625E0` for the full scheduler trace.
  - still untraced: 0x5A707E (a per-type byte read on a model-variant branch) and the exact meaning of flag byte
    0x89C668 (many unrelated systems read other bits of the same byte, so it is unlikely to be preach-specific).
  - **Checked this session: the Ghidra project export (`backup/backup.xml`) adds nothing new to any open question
    here.** None of `preacher_strike_scan` (0x43ABF0), its sibling (0x43AEC0), state 23's handler (0x4D83B0), the
    player-issued preach order (0x43C7A0) or state 5's handler (0x4D6970) have a real (non-auto-generated) name or
    comment anywhere in the export - all four are plain `FUN_<addr>`, and the address ranges they cover carry zero
    `<COMMENT>` entries (checked directly). The one relevant cross-check it does offer: its independently-built
    `unit_type_person` structure (50 bytes, never actually applied to a data address in the export, so it's a
    standalone type recovery, not a placement) assigns real field names lining up exactly with this doc's own
    already-derived offsets into the person-type table at 0x5A7060 - `next_state` at +0x4 (the already-documented
    "0x5A7064" per-type fallback-state table used throughout this section and "Combat"/Whirlwind) and `flags` at
    +0x30 (this section's own preacher/firewarrior target-eligibility byte, bit 0x20) - folded into the reference
    table above. No bit-level names, no help on `candidate+0x11` bit 0x8, the 0x89C668 byte, or the kind-33/state-5
    reconciliation below.
  - **`0x4D850C` now fully resolved** (`test candidate+0x11,0x8; jne 0x4D87E8`): on a roll SUCCESS there are two
    distinct "no new unit" outcomes, not one, both read in full this session. (a) this bit set on the candidate
    skips straight to destroying it via `0x4D4B50` with nothing spawned - confirmed real code, but
    `candidate+0x11` bit 0x8's own meaning is still not pinned down (tested as a bail/exemption flag in at least
    three unrelated functions exe-wide - including preacher_strike_scan bailing on the STRIKER having it set - but
    never found being set at runtime anywhere; every direct write to this byte found this session is a whole-byte
    `mov`, mostly zeroing it, so it looks like a per-type/per-scenario value baked in at allocation rather than
    something toggled in play). (b) separately, just before the spirit-rise push: a per-tribe population counter
    at `[tribe*4+0x89DAE5]` is compared against `0xC8` (200) - at or over that cap, with the force-success tribe
    flag clear, the roll succeeds but NEITHER the old record is destroyed NOR a new one spawned (presumably
    retried on a later tick) - this is the literal mechanism and exact 200-head number behind this section's own
    "capped by the preacher's tribe population" line above, not previously connected to it. Neither path has been
    directly observed live (all 7 real conversions captured so far had a clean GONE+NEW pair), but (b) is now a
    fully understood, confirmed-to-exist mechanic either way, not just a hypothesis.
  - **This same per-tribe force-success flag is PopScript's `GIVE_UP_AND_SULK` switch** (`ai-scripts.md`): `ON`
    sets it - not a dedicated "surrender" flag, it also forces other level-script-dictated outcomes to succeed,
    this preacher-roll cap bypass among them - and calls one more function, `0x41CA10`, since traced to
    completion in a later session; `OFF` just clears it. **The wiki's "everyone retreats to guard the shaman"
    claim is debunked**: `0x41CA10` contains no order reassignment, movement command, group formation or retreat
    of any kind. It is instead a one-shot per-tribe cleanup/punishment sweep (full breakdown in `ai-scripts.md`
    "Other ON/OFF switches"): forced vehicle disembark for non-shaman followers, Angel-of-Death life-crippling,
    hypnotism-timer re-rolling (the normal countdown - `+0xAC`, seeded from `HYPNO_COUNT_X8`/`0x5AA4F4` at
    capture time, `0x4D92B0` ticking it down every 8 turns - is replaced wholesale with `8 + rand(0..63)`,
    uniform in `[8, 71]` steps, regardless of what was left), a ghost sweep, spy-disguise reveal, and "soul
    convert 2" coordinator teardown.
    A further session (checking every real `cpscrNNN.dat`, base game plus the Undiscovered Worlds expansion)
    found all 61 script call sites gated by one of two reused condition templates
    (`INT_MY_NUM_PEOPLE < 8 AND INT_MY_NUM_KILLED_BY_HUMAN > 10`, or `...BY_BLUE > 5`) and never sharing a
    conditional block with a `DO ATTACK` call anywhere - so there is no scripted "all-in attack when
    outnumbered" baked into this command either; where that pattern exists at all (e.g. `cpscr010`/level 1) it's
    a separate, unrelated piece of level script with its own threshold, not connected to `GIVE_UP_AND_SULK`.
  - the candidate sub-state 4 effect burst above (the "sermon's candidate sub-state" subsection) allocates
    `alloc_unit(class=5, type=0xB, tribe=0xFF, pos)` - class 5 is scenery, and `pop3-rev/docs/unit_types` lists
    scenery type 0xB as "wood pile". **Narrowed, not fully settled, in a later session**: `alloc_unit` (0x4ED8A0)
    itself has no per-class/per-type init dispatch at all (checked directly, reading it start to end) - it only
    allocates, zeroes, and stamps class/type/tribe/position, so there is no `init_unit_type_5` to check (that
    premise was wrong). The call site itself is more telling: it fires in a tight loop (while a counter at
    `candidate+0x78` stays positive, decrementing by 100 each time) producing a BURST of several of these objects
    in quick succession, each immediately re-positioned via `0x4EE580` (a generic "snap to the right cell" utility,
    not scenery-specific) and followed by `0x48A050(candidate, 0xB, 0)` (the same "play a canned sound/reaction
    kind" call used all over this codebase) - this is a rapid, linked, self-targeted particle/sound burst
    accompanying the "listening" animation, not a world-placed stockpile, and `tribe=0xFF` (no owner) is consistent
    with a transient effect rather than a real resource pile. Leaning toward "scenery type 0xB is overloaded" (a
    genuine wood pile at level load, the same type id reused for a short-lived visual when spawned this way) over
    "the catalog entry is wrong", but still not proven without either a sprite-selection check for `tribe==0xFF`
    scenery or a live screenshot of the actual burst.
  - the player-issued preach order (kind 33, the preach-order handler 0x43C7A0) walks the preacher up to its
    target and, on arrival, plays a sound (0x9F) on the target and sets the target's own state to 5, chaining its
    command group's kind 0x98 → 0x9B → 0x99 over 40 ticks; state 5's own per-turn handler (0x4D6970) reads as a
    generic "idle near a reference unit" behaviour and never writes the person's own state - this still looks
    unconnected to state 23/preacher_strike_scan, a third, separate preacher mechanism.
    **Re-read end to end this session, both this function and state 5's handler, instruction by instruction (all
    9 of 0x43C7A0's own sub-states plus its cleanup tail, and the whole of 0x4D6970) - confirms the disconnect is
    total, not a tracing gap**: neither function ever calls `alloc_unit`, writes person state 23, or issues order
    kind 17/31/32 anywhere, and state 5 itself is a short, self-expiring 40-tick "face the preacher, play an
    idle-fidget animation from the per-type odds table (0x5A7067, already catalogued under "0x5A7064's" own row)"
    state with no re-arm - once its own `+0x70` timer or the preacher reference runs out it unconditionally reverts
    to the candidate's per-type default (table 0x5A7064), regardless of anything else, exactly like every other
    "give up" exit in this document. Two more findings from the same pass: (1) `preach_order_handler`'s target
    validity check only requires `target+0x2A` (`unit_class`) to be nonzero, never checking for class 1 specifically,
    and its own sub-state 2→3 gate reads `target+0x96`/`target+0x9A` - the same occupant-count/capacity pair
    documented elsewhere as a BUILDING's own occupancy fields - so the kind-33 order's code path is shared,
    unconditionally, with a "preach at a building" target, not a person-only mechanic requiring a separate branch
    (the long-flagged "building variant" TODO item is this same function, not a separate one, though the exact
    gameplay meaning of that occupancy check as applied to a building target is still unconfirmed); (2) the moment a
    target is actually pushed into state 5 (both at sub-state 8's own write and in the cleanup tail's unconditional
    fallback), `target+0xA7` is also set to `0x28` (40) - the same generic "busy" field this document's own open
    questions list elsewhere ("What 'busy' means (unit+0xE bit 7, unit+0xA7)") has never pinned a concrete setter
    for; this is the first confirmed write site found for it.

    **The actual reconciliation, found this session by chasing the OTHER side - what calls `preacher_auto_scan`
    (0x51E7B0, kind 32's issuer) and when**: `preacher_auto_scan` is reached from the generic per-person
    auto-attack rhythm scan (`0x4D4690`→`0x4D4723` for a type-4 unit, already catalogued at 0x4D4690's own row,
    re-read this session for this specific question) which runs for EVERY person every eligible tick regardless of
    its current order - **it is not gated on being idle**. Inside the preacher branch, it skips calling
    `preacher_auto_scan` for exactly one case: the preacher's own active (primary, else secondary) command group has
    kind 0x11/0x1F/0x20 (17/31/32) AND a flag bit (`self+0x76` bit 0x40, setter not traced) is set; for every other
    active kind - including 33 - it calls `preacher_auto_scan` unconditionally. **So a preacher running the
    player's kind-33 preach order keeps getting `preacher_auto_scan` evaluated on it every eligible tick, exactly as
    if it had no order at all.** `preacher_auto_scan` itself consults a second, previously-uncatalogued check,
    `0x4DF140` (traced this session - see its own new row below) to pick between its two modes: that check returns
    true only when the preacher's active group is ALREADY kind 17/31/32, past its own first sub-state, and
    standing still (`+0x5F == 0`) - conditions a kind-33 order never satisfies (its own group kind is 33) - so a
    mid-sermon preacher always falls into `preacher_auto_scan`'s "mode B" (building-candidate only, per that
    function's own row). If `0x51F030`'s building scan finds an eligible candidate, `preacher_auto_scan` allocates a
    brand-new group and assigns it to the preacher's PRIMARY slot via `group_assign(preacher, group, slot=-1)`
    (confirmed from the raw push order at its own call site, matching `group_assign`'s already-documented
    `slot<0` → primary convention).

    **Refined this session, having now surveyed every `group_assign` (0x436D00) call site in the exe (41 total) to
    settle exactly what "pre-empt" means here**: `group_assign(unit, group, -1)` only releases whatever group is
    CURRENTLY sitting in the unit's own PRIMARY slot (`+0x9B`) - it never touches the secondary-slot array at all.
    The player's kind-33 preach order does not live in primary to begin with: **every "give this unit an order"
    path that isn't a self-issued autonomous scan - all 8 of the numbered player/spell order-issuing helpers at
    0x43B180-0x43BB54 (confirmed this session for all 8, not just the 2 previously spot-checked: every one reads
    its own `+0xA6` cursor, just reset to 0, and passes THAT as the slot argument), plus every other one-off
    order-issuing site found in this survey (spell effects, building logic, the per-tribe sweep at 0x41CC20) -
    targets a SECONDARY slot, overwhelmingly slot 0 after the universal "wipe everything first" idiom. The ONLY
    call sites in the whole exe that ever pass `slot=-1` (primary) are self-issued autonomous behaviour scanners:
    `preacher_auto_scan` and its direct siblings for other person types (the ordinary auto-attack issuer inside
    0x4F0460, the firewarrior ranged-auto-attack issuer inside 0x51E9A0/nearby, and two further "if genuinely idle,
    self-issue something" functions at 0x40BD20 and 0x520480) - a clean, exe-wide split between "autonomous
    behaviour always claims primary" and "every directed/externally-triggered order always claims a secondary
    slot". kind 33's own issuer was not located this session (none of the 41 `order_set`/0x438730 call sites pass
    a literal kind of 0x21; it must come from one of the small number of call sites that forward a kind value from
    a register/struct field instead of a literal, not chased further), but every other directed-order path in the
    exe uses a secondary slot, so there is no reason to expect kind 33 to be the one exception - it almost
    certainly lives in a secondary slot too, not primary.

    **So the correct picture is "outranked and parked", not "destroyed and replaced"**: a self-issued kind-32
    order claims PRIMARY without touching whatever secondary slot holds the kind-33 group, but `order_execute`'s
    own resolve step (re-verified this session, `0x4325A7`-`0x4325DF`) always checks primary first and runs ONLY
    that group when primary is nonzero - so the kind-33 group sits alive but completely inert in its secondary
    slot for as long as the autonomous order occupies primary. Per `order_advance`'s own already-documented
    behaviour (above), once that autonomous primary order finishes and releases, `order_advance` scans the
    secondary slots from the cursor and would find the still-live kind-33 group there, making it primary-eligible
    again (i.e. the sermon would resume on its own, not restart from a fresh player click) - PROVIDED nothing else
    wrote over that secondary slot in the meantime. One real wrinkle this doesn't resolve: `preach_order_handler`'s
    own sub-state counter lives at the UNIT's `+0x2D`, a field this document already established elsewhere is a
    generic, shared "current order's own scratch" byte, not a per-group field - and `order_building_approach`
    (kind 32's handler) uses that SAME byte for its own sub-state while it runs as primary. So even though the
    kind-33 GROUP record survives untouched, the PREACHER's own `+0x2D` progress marker for it does not - whatever
    sub-state the sermon had reached is clobbered by the interim kind-32 approach, and what `preach_order_handler`
    sees on resuming (sub-state 0, since nothing was found resetting `+0x2D` back to 0 between orders, so it is
    most likely whatever kind-32 left behind) was not pinned down this session. This resolves the standing question
    of how an explicit player preach command can ever result in a real conversion despite kind 33 itself never
    touching state 23: **it can't, directly - any conversion that follows a player's preach order is actually
    produced by that same preacher's own concurrent autonomous auto-scan, which keeps running throughout, claims
    execution priority over the manual order without destroying it, and is the only path that ever reaches
    `preacher_strike_scan`/state 23.** This is a fully traced, static mechanism; none of it (the pre-emption, the
    later resume, or the `+0x2D` collision) has been confirmed against live play this session, and `0x51F030`'s own
    building-candidate scan radius/eligibility remains unread, so how OFTEN this actually fires in a typical sermon
    is still open.
  - **`preach_order_handler` (0x43C7A0) never calls `alloc_unit` (0x4ED8A0)** - unlike fight/pre-fight (class-10
    controller types 8/9), the sermon/listening mechanism creates no controller object at all; it is pure
    person-state bookkeeping (the preacher's own substates, state 5 on the listener). Our own `combat.md`
    "Sermon" coordinator (`Sermon{preacher,listener,left}`) is plausibly not a faithful structural mirror of this -
    flagged for whoever next reconciles combat.md against this section.
  - **Ordinary attack-eligibility (0x51C4C0, used by brave/warrior/spy/shaman attacking anyone) vs. the
    firewarrior/angel ranged scan (0x51D0B0): RESOLVED live this session**, see the "However, live data shows
    state 23 is NOT a blanket combat immunity" note above (`DIAG8.TXT`) - `0x51C4C0` does NOT exclude state-23
    candidates (8 of 71 observed sermons ended with the candidate pulled straight into pre-fight, state 29);
    only `0x51D0B0` (firewarrior/angel) explicitly does. So "a preacher is attackable unless preaching, and only
    another preacher/shaman can close in to disturb it" does not hold as a general rule either - an ORDINARY
    attacker (not just preacher/shaman) can disturb a mid-sermon candidate directly. The per-candidate-STATE
    table lookup (0x5A6F79, byte offset +1, feeding `candidate+0x11` bit 0x4) that looked like a plausible
    "state changes whether you're attackable" mechanism is now a dead end for explaining this specifically, since
    the live data shows ordinary attacks reaching state-23 candidates regardless; its true role (table layout
    still not re-derived, cross-check against 0x4D3B21's byte+0 bit 0x1 use and 0x41CC20's byte+1 bit 0x20 use)
    is still open, just not for this question. **Correction**: candidate `+0x2E` bits 0-3 are NOT an
    "interrupted" flag at all - confirmed live to be the ordinary `class_counter` rhythm field, see the
    correction above; there is no disturbance-detection mechanism found anywhere inside the state-23 sub-state
    machine itself - the disturbance plainly comes from outside it, via ordinary combat targeting pulling the
    candidate into a different person state altogether (29 or 3), which the sub-state machine never gets a
    chance to react to since it stops running the moment state 23 ends. Still not looked at: whether listener(s)
    in the OTHER, seemingly-unconnected sermon mechanism (person state 5, set by the player-issued preach order
    `0x43C7A0`) have any equivalent re-engage behaviour.

### Sermon and wildmen timings [exe]
Traced 2026-12-08.

Sermon (scan):
- Range: a square of 3 × 3 cells round the preacher, **5 × 5** when it preaches from inside a building standing
  on that building's door cell. No listener limit: every eligible person in the square is struck, every even turn.
  With 4 or fewer listeners the preacher faces the first one; with more it sweeps (every 16 turns: a 40-turn slow
  turn or a snap turn).
- Kind 32 is "preach here": the auto-scan issues it at the preacher's own position when an eligible enemy is
  within 3 × 3 cells; an enemy preacher or shaman in sight gets an attack (kind 21) instead.
- Candidates: **brave, warrior, spy, firewarrior** (never wildman, preacher, shaman, angel) of another,
  non-allied tribe; not in states 2, 3, 14, 20, 23-26, 28, 29, 31, 37, 39-42, 44; not in a vehicle, not disguised,
  not inside.
- First check after `PREACHEE_CONV_FREQ` halved (94-105 turns), not halved in the tutorial (188-212, and the roll
  always succeeds there); after a failed roll 188-212.
- Animations: raise the book (anim 20, once), hold it across the chest (21) for up to 840 turns, with a gesture
  every 16 turns at 50 %: anim 22 or 23 (50/50), voice 0x33 (own tribe) or 0xBD when it has listeners. Anim 24 is
  never used. After 840 turns: release the listeners if another order waits, else start again. A kind-32 sermon
  ends once past 32 turns with no listener.
- A successful roll: no soul flies. A person of the candidate's type is created in the preacher's tribe **at the
  candidate's position** and walks to a point 1280 from the preacher (one of 64 directions) at its speed plus up to
  a quarter; the conversion flash (7/0x3A, hfx 1240-1247) rides on the new person for 8 turns; sound 0x05 plays on
  the candidate, which is then removed.

Wildmen (state 8):
- Tree and shore cooldowns count down every 4 turns while in state 8; a search runs every 16 turns when one is 0.
  The shore search also runs while the tree cooldown is running. Shore cooldown on reaching the shore: 29 + rand 29
  (116-228 turns); tree cooldown 32 + rand 32 (128-252 turns).
- State 6 (walk to the shore): gives up after 128 turns; arrives within 56 units, then state 16.
- State 16 (drinking): 50-99 turns, facing the sea; a prop toggle at turn 25 then every 8-19 turns; sound 0x04 or
  0xBF; then back to state 8.
- Idle between searches: walk a random heading 32-63 turns, then stand 64-127 turns re-facing every 32.

Bored poses: `+0x82` is a shared-standing-spot slot (low nibble the slot, high nibble how many share the spot), so
warriors and firewarriors do push-ups only when standing alone on their spot.
