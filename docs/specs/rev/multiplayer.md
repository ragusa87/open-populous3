# Multiplayer: turns, sync, lobby options, leaving

Part of the original engine analysis ([index](README.md)).

Read in the exe, and checked on 2026-12-25 with two real games (host and one joiner) whose packets were captured.
A second round the same day used 3 and 4 players.
The packet and message layouts, the command line and the matchmaker are in `pop3-rev/docs/network/`; this file has
the rules that matter for a reimplementation, which need not speak the original's format.

## Turn exchange [exe, measured]
A star: every client talks to the host only, over UDP with no guaranteed delivery. The host owns the turns.
```text
client, turn T (0x43E480):
    pop at most one own command; every 32nd turn (T & 31 == 0) add the sync byte ("Sync check")
    command or sync byte present -> send {player, T, command, sync} to the host, once; nothing otherwise
    wait until the host's bundle for T is here, then run T with the commands of the bundle
host, turn T:
    per client: take its queued records with turn <= T, oldest first, stopping after one that holds a command;
        nothing there -> no command from that player this turn. A record older than one already taken is dropped
    send the bundle {T, last agreed sync turn, commands of all 4 players for T, T-1 and T-2}, run T
```
- **The host never waits for a client.** Rate measured with 20% of the client's packets lost, then 30% of the
  host's: 11.3-12 turns/s, as without loss.
- **There is no fixed input delay.** The client stamps its command with the turn it is waiting for; the host puts it
  in that turn's bundle, or in the next one it builds if the command comes late. Measured 30-110 ms from the
  client's send to the bundle, almost always the same turn on a local network.
- At most one command per player per turn. A client's command lost on the way is lost: nothing resends it [exe].
- The turns are the only game traffic: 12 packets/s and 1.2 KB/s from the host to one client, 0.6 packets/s back.

### Lost bundles [exe, measured]
Each bundle repeats the two turns before it, but the receiver (0x4148A0) reads those only when it already holds a
later turn it cannot run yet. With nothing pending, the normal case, it keeps the newest turn alone. So a lost bundle
is repaired only when both bundles after it arrive. Otherwise:
```text
client needs turn N and holds a turn above N + 3 -> ask the host for N, at most once per turn length (0x414A20)
host: still has bundle N + 2 (it keeps 200) -> send it again: it holds N, N+1 and N+2; else "no such turn"
```
All 21 turns asked for in the capture fit this rule. The client then runs the turns it held back and catches up.
"No such turn" makes the client leave the game (0x0C sets the leave bit, 0x4A4CC1) [exe]. It takes a real loss of
over 200 turns: a client frozen for 21 s (about 250 turns) found the packets waiting and caught up within 3 s.

## Sync check and recovery [exe, measured]
**Check.** The sync byte is the low byte of the game's random generator (0x89D178) on turns divisible by 32. A value
of 0 means "no check". The bundle carries every player's byte, so each machine compares by itself (0x414F20), once it
has the byte of every active player for a turn; turns left incomplete for 100 turns are forgotten. All equal: the
host marks the turn as agreed and later bundles carry its number. 84 of 84 checks agreed in the capture.

**Checkpoints.** Every machine saves the whole game state on turn 10, then on every turn divisible by 256 (about
21 s), without any message. The save is tentative until a sync turn at or after it is agreed; then it replaces the
last good checkpoint (0x442F40, 0x442E10).

**What a checkpoint is** [exe, file read]: a raw copy of one memory block, not a field-by-field format. The game state
sits in one contiguous block of globals, 0x89D178 to 0x96EADC (858 468 bytes): random generator, turn counters,
tribes, map cells, the unit pool, script state. Saved games are
written through the same helpers.
```text
save (0x442F40): refresh the message records kept in the block; wood-search lists: pointers -> node numbers (1-based)
    write the block as it is to GAMNTnn.DAT, no compression, plus a 68-byte GAMNTnn.VER (format version 107, a
    build date, a sum over part of the state); turn the node numbers back into pointers
load (0x443260): version must be 107, then the file is read straight over the block; the sum is not checked
    fix up: wood-search node numbers -> pointers; the tribes' function pointers set again from their kind numbers
    rebuild what lies outside the block: unit lists, per-tribe lists and counts, pointer mode, messages
```
Other pointers, such as those linking units, are written as plain addresses: the exe always loads at the same place
and the unit pool is a fixed array, so they are valid again (the unit lists are relinked anyway).

**Recovery.** On a mismatch:
```text
host: puts "reload checkpoint" (tribe command 0x29, attempt number) in its own slot of the bundle
every player, running that turn: load the last good checkpoint of its OWN disk; the network turn (0x89D184)
    carries on, the game's own turn counter (0x89D188) goes back with the state; pending
    commands and sync bytes are dropped; then the start-of-game handshake again
attempt = 1, or the previous + 1 when the last mismatch was less than 5 s ago
attempt above 4 -> the sync check is switched off for the rest of the game
```
Forced live by changing the client's generator: caught at the next check, both playing again 0.4 s later, in sync
since. What was played since the checkpoint is undone. Because the reload is local, nothing has to be transferred;
a second path that streams the whole 858 468-byte state from the host exists and was never used.

Limits of the original's check: one byte lets 1 mismatch in 256 through each time, and a drift that has not changed
the random draws yet is not seen.

**By hand** [measured with 4 players]: F9 saves this same checkpoint on every machine and F8 reloads it on every
machine, whoever presses it, with nobody asked (ui_cmd 0x42 / 0x40 -> tribe_cmd 0x28 / 0x29). One joiner's F9 at turn
~390, then another's F8 at ~510: all four went back to ~390. The F9 save too only counts once a sync check agrees. Every
player sees the banner of a resynchronised game, with the name of the one who pressed.

## During the match [exe, measured]
What the multiplayer flag (0x89C661 bit 0x8) changes, from every place that tests it. Not in the list: tests that
only keep the camera's or the fog's local state out of the simulation.

**Start.** Placed people other than shamans become wildmen (0x484FED), whatever tribe the level gives them; the
site's levelling then converts those standing round it, 6 on the release's levels. Tribes above the number of
players are left out. No AI scripts, messages or tutorial hints, no single-player autosave.

**Keys.** P, F8 and F9 go out as commands, so every machine does the same on the same turn:

| key | effect |
|---|---|
| P | pauses for everybody; **any** player can then unpause. The others see who paused. The network turns go on while paused, the game's own turn counter stops |
| F9 / F8 | save / reload for everybody ("Sync check and recovery") |
| Shift + `+` / `-` | game speed: refused, unless in cheat mode |
| Esc | the menu, with Continue, Options and Quit only; the game goes on behind it |
| M | chat (rev/ui.md "Chat (multiplayer)") |

**Alliances.** Shift or Alt + click on another tribe's colour button flips the clicker's own bit for that tribe
(rev/ui.md "Alliances"); refused once the clicker's `+0x931` is set. One-sided: when the host broke with a
joiner, the joiner's own bit stayed (seen live). Every player reads who allied or broke with whom. No limit, delay or consent.

**Winning and losing** (0x418E30, every 16 turns from turn 32):
```text
a tribe with no people left           -> out for good: its player has lost, sees the whole map and may go on watching
one tribe left                        -> it wins
several left, and EVERY pair of them allied in BOTH directions -> all of them win, together
otherwise                             -> go on
```
- A player already out does not win with its allies. No tribe left at all: nobody wins.
- If everyone picks the same side in the lobby, everyone wins at the first check (seen with 2 players).
- The winner's people cheer. The game does not stop: Space shows the level's statistics, Space again leaves, as
  "Leaving" says; the others go on. Nothing pauses for the statistics, unlike in single player.

**Shaman lives** (when limited): each death takes one; at the last her site sinks and she does not come back, her tribe
plays on without her (rev/people.md "Shaman reincarnation timing").

## The lobby screen [exe, measured]
One page: page 8 of the front-end system (rev/menus.md "Navigation logic", same keys and mouse). It comes after
creating or joining a session, and again after a game. Everything below was checked live with a host and one joiner,
except what is marked. Layout widget by widget: `pop3-rev/docs/network/lobby.md`.

**Four views**, picked by two flags (0x40EC80, every frame):

| part | main view, host | main view, joiner | level list open (host only) | restrictions open, host / joiner |
|---|---|---|---|---|
| player table | yes | yes | yes | yes / yes |
| level name, 5 options | can change | shown, disabled | no | no |
| Restrictions button | yes | yes | no | no |
| Level List button | yes | no | no | no |
| Start | yes, if a level is chosen | no | no | no |
| Back | yes | yes | no (Esc still leaves) [exe] | no (Esc still leaves) [exe] |
| chat log and line | yes | yes | yes | no |
| own buttons | | | OK | Reset and OK / OK only |

While a session is being created or joined, a line of status text and Back are all there is; a failure goes back to
the page before.

**Player table**: 4 rows at most, one per player, own row highlighted.

| column | content | click on the own row |
|---|---|---|
| name | the player's name | nothing |
| side | neutral at first | neutral -> evil -> good -> neutral |
| ping | average round trip to the host in ms, at least 1 | nothing |
| ready | yes, no, or "no level" | yes / no; refused when this machine does not have the level |

- The host starts ready, a joiner not ready. Other rows do nothing. All ready states and sides are reset when a
  session is created or joined, not when a setting changes: a player stays ready after the host changes the options
  or the level. Only "no level" goes back to "no" when another level is picked.
- "No level": a client without the level file tells the host every 500 ms [exe].
- A sound (0xE0) plays when a player joins.
- On the direct-link services (modem; inferred), the lobby closes as soon as a player leaves [exe].
- **The host leaves the lobby**: the first other player becomes host and gets the host's controls, the rest stay. The
  new host is not ready: it has to say so itself.
- **Bugs when a player who was not the last leaves** (seen live; do not copy). The slot stays empty until somebody
  joins, the table closes up on screen, but two things still go by slot number:
  - clicks (0x410730) count only on the row whose number is the player's slot. With slots 0, 2, 3, the player of slot 2
    had to click the row of the next one, and slot 3 had no row: never ready, so no Start;
  - sides at the start: tribe n takes the side of slot n. Slots 0 and 2 chose the same side, and tribe 0 was
    allied with the player of slot 3 instead.

**Tribe and colour** are not chosen, and the lobby does not show them. A joiner takes the first free slot (the host has
slot 0); at the start the slots in use are numbered in order, without gaps, and that number is the tribe (0x40F195):
0 blue, 1 red, 2 yellow, 3 green. It also decides the start position, the level's one for that tribe. Live: host blue,
joiners red, yellow, green in slot order. After a player left: slots 0, 2, 3 became tribes 0, 1, 2.

**Level list** (host): only levels numbered 80 and up whose header's player count is **exactly** the number of players
connected (0x4C3A00). The release has 5 for 2 players, 5 for 3 and 5 for 4; none for 1, so a host alone has no level
and no Start.
```text
a player joins or leaves -> the list is rebuilt, its FIRST level is chosen, the restrictions go back to that level's
picking a level          -> the restrictions go back to that level's own (earlier changes are lost); options are kept
```
The list has one line per level, its name; a click chooses it, OK closes the list.

**Added levels** [exe, measured]: nothing registers a level, its files are enough. A copy of a shipped level under a
free number was listed, chosen and played by two players.
- Files in `LEVELS`: `levl2NNN.hdr`, `.ver` and `.dat`, NNN from 080 to 253. The headers are read once, when the front end
  starts (0x4C3990); a `.ver` with a version below 10 is skipped. The number of players is header byte 88.
- The name comes from a fixed table (rev/levels.md "Level header tribes, level 54 and level names"). A number outside
  it gives a blank line, which a click did not select. 134 is the one number with a name and no level in the release.
- **A level is never sent to the other players.** A client without it shows "no level" and blocks Start. Once its files
  are there it can become ready without restarting: a first click gives "no", a second "yes".
- The check is only that the header file exists under that number: two different levels with the same number are not
  noticed in the lobby [exe].

**Restrictions**: 25 rows, 8 on screen, each "with" or "without"; a click flips it. In this order:
- 17 spells: Blast, Convert, Shield, Ghost Army, Swarm, Invisibility, Land Bridge, Lightning, Hypnotism, Tornado,
  Swamp, Flatten, Earthquake, Erosion, Firestorm, Angel of Death, Volcano;
- 8 buildings: hut, watchtower, warrior, preacher, spy and firewarrior training, boat house, balloon hut.

"With" means every player has it from the start of the game, "without" that nobody does (a level can still grant it
in play). Reset takes the level header's own values back. The special spells are not in the list: they have their
own option.

**Chat**: a 63-character line that is always listening, Enter sends it (an empty one sends nothing), Esc does not send.
It goes to everyone, the sender included; there are no recipients here, unlike in the game. The log keeps 8 lines,
each with its sender's name in the player's colour. It is emptied when the page opens.

**Start** (host): looks at the players in slot order and stops at the **first** one who is not ready: the chat then
says that the game will start when that player is ready. Joiners see the right name; the host's own copy shows the
host's name instead (seen live, a bug: do not copy). With everyone ready the setup goes out and the level loads
("Lobby options" for what it carries).

## Lobby options [exe, measured]
The five options of the lobby's main view. All are off when the game starts; nothing resets them between two lobbies
(static, not checked). The host sends them all on every change and every 2 s. One option byte
(0x89BC61), applied when the level is loaded (0x486240, 0x42CA00):

| bit | option, values in cycling order | effect in the game |
|---|---|---|
| 0x01 | Fog of War: off, on | the level's fog flag (rev/fog-of-war.md "Fog of war") |
| 0x02 / 0x08 / 0x04 / 0x10 | Guest Spells: off, Teleport, Armageddon, Bloodlust, random (one of the three) | given to every tribe (rev/spells.md "Spell grants: vaults, Bloodlust, hidden spells"); one bit at most |
| 0x20 | Shaman lives: 1, 4, 10, unlimited (the default); the count in a second byte | the tribe's lives counter (rev/people.md "Shaman reincarnation timing"); clear: unlimited |
| 0x40 | Force 640x480: off, on | display only: the match runs at 640x480 on every machine (inferred) |
| 0x80 | Forge World: off, on | the 30 s shaping phase (rev/ai.md "Forge World") |

- A sixth option, Start Mana (off, 25, 50, 75%), exists in the data, is never shown and does nothing.
- Guest Spells is locked to off on a level whose header has flag 0x10 (byte 98; 4 of the 15 levels). Trying to change
  it sends a fixed chat line to everyone [exe].
- **Restrictions**: two masks, spells and buildings allowed. They start as the level header's, the host may change
  each entry or reset them, and they replace every tribe's own masks at the start.
- **Team** ("camp"), chosen by each player for itself: neutral (the default) or one of two sides. At the start,
  players with the same side are allied both ways; a neutral player is allied with nobody, not even another neutral
  one (0x516EB0). It is only a starting point: alliances can change in the game.
- **Ready**, set by each player for itself: no, yes, or "cannot load this level" (sent by a client that lacks it;
  another level resets it). Start works only when everyone is ready ("The lobby screen").
- The random generator's seed: the "random" special spell is drawn from the game's own generator, so every machine
  draws the same one.

## Leaving [exe, measured]
```text
client quits      it tells the host, the host tells everyone, at once: its people die, the tribe is inactive
host quits        it announces a stop turn a little ahead and waits for the clients to reach it; then it names the
                  first other player as the new host (repeated every 0.5 s for 4 s) and leaves
a client is silent  the game goes on without its commands; 60 s after its last packet the host issues "player dropped"
                  (tribe command 0x1C, argument 4) for it, every turn from then on
the host is silent  the clients stop on the next turn. After 10 s a dialog: "disconnect in N", counting down to 60 s
                  of silence, with Retry (the count starts again) and Quit. The host comes back: it closes, the game
                  catches up. At 60 s each client leaves the game: nobody takes over from a host that died
```
With 4 players: one quit, then the host; the first remaining player became host and the last two, allied, played on
without a break and won together. A silent client makes a notice on the host's screen after 10 s, in a 2-player game
only [exe].

In a two-player game the one who stays wins the level in the first three cases, also when that is the client the
departing host has just made host. A client sends a sign of life every 6 s, as its commands alone can be 2.7 s apart.
