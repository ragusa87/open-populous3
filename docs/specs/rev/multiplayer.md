# Multiplayer: turns, sync, lobby options, leaving

Part of the original engine analysis ([index](README.md)).

Read in the exe, and checked on 2026-12-25 with two real games (host and one joiner) whose packets were captured.
The packet and message layouts, the command line and the matchmaker are in `pop3-rev/docs/network/`; this file has
the rules that matter for a reimplementation, which need not speak the original's format. Not tested: 3-4 players.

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

## Lobby options [exe, measured]
The host sets the level and the options and sends them all on every change and every 2 s. One option byte
(0x89BC61), applied when the level is loaded (0x486240, 0x42CA00):

| bit | option | effect in the game |
|---|---|---|
| 0x01 | Fog of War | the level's fog flag (rev/fog-of-war.md "Fog of war") |
| 0x02 / 0x08 / 0x04 / 0x10 | special spell: Teleport / Armageddon / Bloodlust / one of the three at random | given to every tribe (rev/spells.md "Spell grants: vaults, Bloodlust, hidden spells"); one bit at most |
| 0x20 | limited shaman lives, 1, 4 or 10 in a second byte | the tribe's lives counter (rev/people.md "Shaman reincarnation timing"); clear: unlimited |
| 0x40 | Force 640x480 | display only |
| 0x80 | Forge World | the 30 s shaping phase (rev/ai.md "Forge World") |

- The special spells option cannot be changed on a level whose header has a flag for it: it reads as off.
- **Restrictions**: two masks, spells and buildings allowed. They start as the level header's, the host may change
  each entry or reset them, and they replace every tribe's own masks at the start.
- **Team** ("camp"), chosen by each player for itself: neutral (the default) or one of two sides. At the start,
  players with the same side are allied both ways; a neutral player is allied with nobody, not even another neutral
  one (0x516EB0). It is only a starting point: alliances can change in the game.
- **Ready**, set by each player for itself: no, yes, or "cannot load this level" (sent by a client that lacks it;
  another level resets it). Start works only when everyone is ready; otherwise it posts a line in the chat for each
  player who is not.
- The random generator's seed: the "random" special spell is drawn from the game's own generator, so every machine
  draws the same one.

## Leaving [exe, measured]
```text
client quits      it tells the host, the host tells everyone, at once
host quits        it announces a stop turn a little ahead and waits for the clients to reach it; then it names the
                  first other player as the new host (repeated every 0.5 s for 4 s) and leaves
a client is silent  the game goes on without its commands; 60 s after its last packet the host issues "player dropped"
                  (tribe command 0x1C, argument 4) for it, every turn from then on
the host is silent  the client waits for the next turn; it gives up after 60 s [exe, not tested]
```
In a two-player game the one who stays wins the level in the first three cases, also when that is the client the
departing host has just made host. A client sends a sign of life every 6 s, as its commands alone can be 2.7 s apart.
