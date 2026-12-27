# Multiplayer backlog

Open work on multiplayer. Facts: [multiplayer.md](../specs/multiplayer.md). Priority tier: 7 (see
[TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave undone.

- [ ] Network driver: send `Schedule::close_local`'s turn as `Message::Tick` every tick, feed peers' turns to
  `receive`, 2-3 ticks of delay (the schedule is done, single player only today). Exchange `Handshake` at the start
  and refuse a mismatched join.
- [ ] A slow or silent peer must not stop the others (rev/multiplayer.md "Turn exchange", "Leaving"): the original's host
  closes every turn on time and a late command goes into the next one. Ours (`Schedule::ready`) waits for every player.
  Let the host collect the commands and send each closed turn to all; drop a player silent for 60 s.
- [ ] Desync check: send `Message::Checksum` (`GameMap::checksum`, done) every 32 ticks and compare it; nothing sends it
  yet (rev/multiplayer.md "Sync check and recovery").
- [ ] Desync recovery (same section): each peer keeps a snapshot every 256 ticks (`save.rs`'s `Snapshot`, in memory is
  enough), good once a checksum at or after it agrees on every peer; on a mismatch all go back to the last good one, on a tick the
  host names. Tell the players when it keeps failing: the original silently stops checking after the 4th try in a row.
- [ ] Host/join UI and reconnect; set `GameMap::multiplayer` at a multiplayer game's start.
- [ ] Lobby page (rev/multiplayer.md "The lobby screen"): a table of up to 4 players (name, side, ping, ready; each
  player changes only its own side and ready state), the settings, chat, Back. Only the host changes settings and
  sees the level list, Reset and Start; a joiner sees the same values disabled, and may open the restrictions.
  Identify a player by its id, never by its row: the original mixes them up once a player has left (same section).
- [ ] Choose your tribe in the lobby (ours: the original gives it by slot order, rev/multiplayer.md "The lobby screen",
  "Tribe and colour"): a tribe column in the player table, each player changes its own; the tribe sets the colour
  and the start position. Only the tribes the level has a start for (the first N on an N-player level). Default: the
  first free one. Two players may pick the same one while in the lobby, both rows are marked, and Start is
  refused, naming them, until they differ. A pick the new level does not have goes back to the default. The
  player-to-tribe table goes out with the game setup: nothing may assume that tribe = slot, or that the host is blue.
- [ ] Lobby level list (same section): only levels made for exactly the number of players connected; a player who joins
  or leaves changes the list. Ours should keep the chosen level when it still fits: the original always goes back
  to the first one. Picking a level takes its own restrictions back.
- [ ] Added levels (rev/multiplayer.md "The lobby screen"): list any level file made for the player count, with a name of
  its own. The original neither sends a missing level nor notices a different one under the same number: the host
  announces the level's name, size and a hash of its files, each peer looks for that hash among its own levels.
- [ ] Send a missing level (ours, not in the original; needs the lobby and "Added levels"): the peer is asked first, with
  the level's name, size and who offers it. Yes: `.dat`, `.hdr` and `.ver` (about 193 KB) come in chunks, progress in
  its lobby row, hash checked before it can be ready. No: "no level", Start stays blocked.
  - Never send a level of the original game (known hashes): the peer needs its own install.
  - A map of a community pack: the whole pack is offered (its name, creator, size), with the same rules
    (docs/plans/README.md "Community map packs"); its extra files (skies) are left out at first.
  - Untrusted data: size cap, only those three files, file names made from the hash, a damaged level refused
    without a crash. Saved in our data folder, never in the game's install.
- [ ] Lobby options (rev/multiplayer.md "Lobby options"): fog of war, guest spell (off, Teleport, Armageddon, Bloodlust,
  random; locked to off on some levels), shaman lives (1, 4, 10, unlimited), Forge World (triggers.md), 17 spell
  and 8 building restrictions. Same side = allied at the start; neutral players are allied with nobody. Not
  needed: Force 640x480, Start Mana.
- [ ] Lobby Start (same section): refused while a player is not ready, saying who in the chat (name all of them; the
  original names the first only, wrongly on the host's screen); a player without the level is shown as such.
- [ ] Network readout during a match, dev mode only, beside the camera readout (`camera_debug.rs`, F3 hides it). Ours:
  the original shows the ping in the lobby only and stops pinging once the match starts, so keep pinging. Per player
  the round trip to the host in ms, own orders that ran later than the tick they were meant for, ticks waited for,
  seconds since the last packet (dropped at 60). Display only: never read by the simulation, never in the checksum.
- [ ] Leaving (rev/multiplayer.md "Leaving"): a player who quits is out at once; when the host quits, the first other
  player becomes host and the game goes on, in the lobby too. The last one left wins.
- [ ] Lost connection (same section): after 10 s without the host a dialog with the seconds left, Retry and Quit; the game
  resumes if the host comes back. The original ends the game for everybody at 60 s when the host died: ours should hand
  over to the first other player, as when it quits.
- [ ] Pause as a `Command` (rev/multiplayer.md "During the match"): anyone pauses, anyone unpauses, all see who did it.
  The turns keep flowing meanwhile. Game speed is refused in a match (single player only today, `game_speed.rs`).
- [ ] Reload by hand, F8 / F9 (rev/multiplayer.md "Sync check and recovery"): the original lets any player send everybody
  back with no question. Ours: ask the others first, or leave it out.
- [ ] A match's start (rev/multiplayer.md "During the match"): placed people except shamans become wildmen, no scripts or
  messages. Refuse Start when all players picked the same side: the original has everybody win at turn 32.
- [ ] Losing and winning (same section): a player with no people sees the whole map and may stay to watch; the
  statistics never pause the others; leaving them leaves the match.
- [ ] Chat: `M` opens an 80-character line (other keys do nothing while typing); a toggle per other tribe plus "All"
  picks the recipients, the last one cannot be unticked, none or "All" broadcasts (rev/ui.md "Chat
  (multiplayer)").
- [ ] Chat moderation (ours: the original has none), lobby and match alike. No ban: a kicked player may join again.
  - Mute: each player hides another's messages on its own screen, for the session; the muted player is not told.
  - Kick: host only. In the lobby the slot is freed at once; in a match it asks for confirmation, then counts as that
    player leaving ("Leaving"), on the same tick for every peer. The player is told, the others see a chat line.
  - Limits, enforced by the host, which relays the chat: message length (63 characters in the lobby, 80 in a match)
    and messages per second; what is over is dropped and only its sender is told.
  - Optional word filter, off by default, local to each player: it changes what is shown, not what is sent.
- [ ] Document wire kinds 13-19 (`ClearSwamp`, the patrol/formation commands) in multiplayer.md "Wire format".
