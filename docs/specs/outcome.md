# Winning and losing

`GameMap::outcome: Option<game_core::outcome::Outcome>` is the match's one and only result: `winner: Option<u8>`
(`None`: a draw), `reason` (`Eliminated`, `Armageddon`, or `Scripted`: a level script's `TRIGGER_LEVEL_WON` (blue
wins) or `TRIGGER_LEVEL_LOST` (the script's own tribe wins), `ai_script.rs`, our own reading of "ends the level", not
traced; ai-scripts.md "Level events"), and the tick it was declared. `GameMap::declare_outcome`
is the single write path, idempotent: the first call wins, every later one is a no-op, so nothing can un-declare or
relabel a result once set. The instant it succeeds, every unit still acting stands down to `Idle` (a death already
in train — `Dying`, `Dead`, `Spirit` — finishes on its own instead of being cut short). From the next tick on,
`GameMap::tick` freezes the same systems an Armageddon match suspends (below) — training, building work, wrecking,
spotting/attacking, mana/spellbooks — plus a `Dead` shaman's reincarnation, so nothing trains, builds, demolishes,
fights or comes back from the dead once the result is in; `GameMap::apply` rejects every `Command` on top of that,
same as while an Armageddon match is active. What keeps running past that point is purely cosmetic, and only for the
winning side — the winner and its allies still in, `GameMap::on_winning_side`; on a draw (`winner:
None`) nobody gets it: every living unit of theirs permanently shielded (`shield_everyone_once_ended`: sets `Unit::statuses.shield` directly rather than casting
Magical Shield, which covers only the nearest 6 - a whole side at once is a different shape) and,
client-side, a small happy jump and celebrating pose on every one of theirs (`units/mod.rs::victory_bounce`,
`bounce_start`, our own invented stand-in, not traced from the original; our own units jump in their pictures instead,
unit-art.md "What the game plays differently with them") — the "victory lap" epilogue. The losing
side's survivors just stand there, frozen like everyone else, not celebrating.

Client-side, the original's flow (rev/ui.md "Player input: the keymap and HUD clicks"): once the outcome is set the
game plays on, a line at the top saying how it ended and that Space goes on (`game_end::hint_line`), until Space
(with no plan held and no flyby to skip, `game_end::end_step`) opens the win/lose dialog, the level's status screen
(`game_end.rs`, `AppState::Ended`: headline, reason, the time played and every tribe's people, built buildings and
mana, `status_screen::status_rows`; wording and art our own, the original's screen's contents not traced; both on the message
dialog's dark card, `messages::CARD`; dev
hooks `GAME_END=victory|defeat|draw`, straight to the dialog, and `GAME_END=eliminate:<tribe>` with
`GAME_END_TICKS` of at least 16, the tribe-out check's rhythm). Only Space (or a click on its button) closes it,
leaving the level. In the tutorial Space leaves at once, with no dialog (rev/levels.md "Campaign progress and the
tutorial flag"). Unlike `AppState::Paused`, `Ended` does **not** freeze the simulation or rendering (`menu::Gameplay`
runs in both `Playing` and `Ended`) — only manual input (camera, selection, orders, spell-casting) is locked
(`armageddon::input_locked`), so the epilogue above is actually visible behind the dialog.

## Automatic elimination

Checked at the very end of `GameMap::tick` on the tribe-out turns only (`check_elimination`,
`outcome::tribe_out_check_at`: every 16 turns, from turn 32, as the original's check below): a tribe is out when it
has no living person right then (`GameMap::tribe_wiped_out`, `Unit::is_person`, by current owner). A tribe reduced
to a `Dead`-and-respawning shaman is out at the next check; a shaman whose tribe has no living person does not come
back (`GameMap::tick`'s `orphaned`), and once the match has ended, per the freeze above, nobody does.

A tribe whose reincarnation is off (`DO SET_REINCARNATION OFF`, no enabled site), or a multiplayer tribe out of
lives, only stops getting its shaman back: its other people play on, and it is out when its last person dies
(rev/people.md "Shaman reincarnation timing" [exe]). (Ours used to kill the whole tribe with its shaman, from a
level-1 run that was one Lightning strike carbonizing all 7 red people at once, rev/ai.md "Level 1, live: when
red trains, and what the bridge really triggers", corrected; removed.)

The original's tribe-out check [exe] (rev/turn.md "Tribe-out check: every 16 turns", traced statically):
- It runs **every 16 turns** (the turn a multiple of 16, after turn 16), not every turn.
- A tribe is out when it has **no living person**: people inside buildings and in vehicles count; buildings,
  wildmen, Angels of Death, ghosts and spirits do not.
- Going out removes the tribe's pending shaman spirit, sinks its site's pillars and puts its buildings on a fast
  decay clock. So a tribe left with only a dead shaman waiting to come back is out at the next check, and she never
  comes back (measured: her spirit was deleted at the next turn divisible by 16, the tribe's buildings gone with
  it). It also leaves the tribe's Angels of Death at life 2.
- Ours (`GameMap::tribe_goes_out`, from `check_elimination`): the tribe is marked out (`TribeState::out`), its site
  disabled and marked sinking (`ReincarnationSite::sunk`: the client lowers one more pillar every 8 turns, slot 7
  first, each over 32 turns, about 88 in all), its Angels of Death left at `OUT_ANGEL_LIFE` 2, and its buildings put on
  the fast clock (`decay_gone_tribes`): a first 100 wood lost within about 3 turns, then `OUT_DECAY` 24 and up to 127
  more wear a turn, 100 wood every ~23 turns, the vault never (rev/turn.md "Tribe-out check: every 16 turns" [exe]).
  A shaman spirit of a tribe without people already never comes back (above).
- Single player: the player loses with no person left (or on the script's level-lost trigger, which kills every one
  of its people), and wins when every opponent is out (or on the level-won trigger). Multiplayer: any tribe with no
  person is out, then the alliances decide the winner. Ours: single player is one human tribe among computers
  (`Tribes::only_human`); it has lost at the first check without people, even with computers left that are enemies.

The tribes left win together when every pair of them is allied both ways (`Tribes::win_together`,
rev/multiplayer.md "During the match" [exe]): not through a third tribe, nor by an alliance only one of them declared,
and a tribe already out does not win with its allies (`GameMap::on_winning_side`). The check is skipped entirely on single-tribe maps (every
sandbox/editor map) and once a result is already declared.

## Tribes and alliances

`GameMap::tribes: game_core::tribes::Tribes` is the tribe roster and starting alliances, read once from the level
or generator and never re-derived from mutable state — unlike `GameMap::sites.len()`, it stays correct even for a
tribe with no reincarnation site at all (a real mode: it just can't reincarnate if its shaman dies, not a
hypothetical). From an original level, the roster comes from the distinct owners among its shaman things (the same
set `site::sites_from_level` builds sites from, but independent of whether a site also exists for each); allies
default to "every tribe allied with itself only" and are overwritten by the level header's real bitmask
(`LevelHeader::allies`, [level-format.md](level-format.md) "DefaultAllies") when one exists. Generated maps and
sandboxes derive the roster from their `sites` list instead (1:1 there, no header to read allies from).

`Tribes::teams()` groups tribes by alliance transitively (two tribes allied only via a shared third still count as
one side), only to seat allies next to each other in Armageddon.

Allies never attack each other: `attack::attack_goal` and `spotting::first_seen` skip them. The spells and shots
whose damage the original keeps to enemies skip the caster's side too (rev/spell-effects.md "Friendly fire":
blast, firestorm and insects do not damage allies): Blast pushes friendly people (own, allied, wildmen) only on its
last turn, at most `BLAST_FRIEND_AFFECT` of them, and never hurts them (`blast.rs`); Firestorm's fireballs neither
hurt nor panic them (`panicking_blast`); the swarm stings and raids
only enemies (`swarm.rs`); a firewarrior's shot hurts only enemies in its cell (`firebolt.rs`, rev/combat.md
"every enemy (not of an allied tribe)"). A preacher preaches only to people of a tribe it is not allied with
(`sermon.rs`, rev/preach.md). The original's test is one-way: the acting tribe's own mask (`mask[actor] & other`,
every site read: the melee scan, the AI's attack helpers, the angel, the spy notice, rev/combat.md "Auto-attack"),
and an alliance is set by one side only (the in-game toggle, `tribe_cmd 0x49`, flips only the issuer's bit). Ours
does the same (`Tribes::friendly(actor, other)`); only who wins with whom reads both masks
(`Tribes::win_together`). The spotting people
do while carrying out most orders (rev/combat.md "Auto-attack", per-kind radius) skips allies the same way.

## Armageddon

Stops the match and settles it, aimed like Blast or Lightning. The trace has one line for it (rev/spell-effects.md
"Per spell" 18: clears the map, turns every building into one person, gathers every tribe on an arena around the
target, makes them fight, anyone more than 9 cells away dies); the rest is the user's own design, in
`crates/game-core/src/armageddon.rs`. Every number below is `[ours]` unless it is the trace's.

1. **On cast** (`Spell::Armageddon { at }`, `GameMap::start_armageddon`), at the height point nearest `at`
   (`arena_centre`):
   - every shaman dying, dead or gone whose tribe still has a reincarnation site is brought back, whole and at
     once (`revive_shamans`), then every site is removed (`remove_reincarnation`): nobody comes back from here on,
     and their stones are no longer drawn;
   - every building becomes one brave of its owner at its door (the trace's "turns every building into one
     person"); then every building, totem and vehicle goes, their people set down where they were (at the door,
     or where the vehicle stood); wildmen, angels and Ghost Army copies go; every fight and formation ends and
     everyone stands idle (`wipe_for_armageddon`); the trees on the arena and its rim go;
   - the arena is carved into the ground (`arena_heights`), square: a flat floor `FLOOR_HALF` (5) cells out each
     way at the centre's height (at least `FLOOR_MIN`, above the sea); on each of its 4 sides a slope
     `SLOPE_CELLS` (4) deep rising `SLOPE_STEP` (80) a cell, walkable; behind them a rim `RIM_CELLS` (2) wide,
     `RIM_HEIGHT` (400) higher, a cliff nobody walks up. Floor and slopes together are the trace's 9 cells;
   - every tribe with a living person on the map takes part, in the level's roster or not (`armageddon_sides`,
     allies next to each other). Each gets a slope (two tribes face each other; allies on neighbouring slopes):
     its people in rows from the slope's foot up (`arena_offset`), its shaman at the top corner at the end of its
     slope (`shaman_offset`).
2. **Arriving** (`Phase::Arriving`): the match teleports them in one per turn (`WorldEvent::Arrive`,
   `Unit::arrive_at`: they land like a teleported shaman, dropping in with a puff of dust). The shamans come first,
   then one person of each tribe in turn (`arrival_order`). Anyone standing in the sea at the cast (set down off a
   boat) is teleported at once instead, before drowning.
3. **Gathering** (`Phase::Gathering`): `GATHERING` (3 s) once the last has landed, everyone standing.
   Until the fight, nothing starts one: no challenge, melee or sermon (`GameMap::detect_coordinators`).
4. **Fighting** (`Phase::Fighting`): every follower first runs down into the middle (`WorldEvent::Rally`, a move to
   a quarter of the way out from the centre it was, keeping its place in the ranks); then combat-seeking runs
   again, and every turn each idle follower, or one going for an enemy already in a fight while a free one is left,
   is sent at the nearest free enemy follower it may attack (else the nearest; `WorldEvent::StrikeBack`). No shaman
   is auto-attacked, and no shaman auto-attacks (`spotting::first_seen`): only the fighters settle it. Anyone on
   the ground past `ARENA_HALF_CELLS` (9) from the centre, only ever someone thrown onto the rim or out, is struck by
   a bolt (the trace's "anyone more than 9 cells away dies").
5. Every turn of the fight, a tribe still in it whose followers are all dead is out: its shaman's shield drops
   (`WorldEvent::Shield { steps: 0 }`) and a bolt strikes where she stands, the Lightning spell's own effect
   (`lightning::effect`, drawn like any cast) cast by nobody, so it spares no shaman; with no site left, she does not
   come back. The tribes still standing keep their shaman shielded (`SHIELD_STEPS`, topped up every turn).
6. Once the standing tribes are all allied both ways (`Tribes::win_together`), it wins (`WorldEvent::Declare`). If every side
   falls the same turn it is a draw and nobody is struck; still undecided `STALEMATE` (180 s) into the fight, a draw.

While a match is active (`GameMap::armageddon()`), the economy and the AI are suspended, `GameMap::apply` rejects
every `Command`, and the client locks every manual input (`armageddon::input_locked`). The camera flies to the
arena, framing it whole (`ORBIT_DISTANCE`, `ORBIT_PITCH`), and turns around it for the whole match (`orbit_yaw`,
`ORBIT_SPEED`: a full turn in about 40 s, on UI time).

As the match starts the screen flashes white, fading in 0.9 s into a dark red tint that stays for the match
(`veil_colour`), and a bar per tribe at the top shows the share of its fighters left, its shaman not counted
(`survivors`); all `[ours]`.

Not done: the trace's "weakest shaman struck by blast or lightning at intervals" (the design strikes a shaman when
her fighters are gone instead).

## Local player
The client assumes the local player is blue (`units::PLAYER`): `game_end::verdict`'s `local`, spell casting, camera
and HUD all read it. Multiplayer needs it per session ([todo/outcome.md](../todo/outcome.md)).
