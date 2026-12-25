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
- [ ] Host/join UI, lobby, reconnect; set `GameMap::multiplayer` at a multiplayer game's start.
- [ ] Lobby options (rev/multiplayer.md "Lobby options"): level, fog of war, special spell, shaman lives (unlimited, 1, 4,
  10), Forge World (triggers.md), spell and building restrictions, per player a side and a ready state. Same side =
  allied at the start; neutral players are allied with nobody. Force 640x480 is not needed.
- [ ] Leaving (rev/multiplayer.md "Leaving"): a player who quits is out at once; when the host quits, the first other
  player becomes host and the game goes on. The last one left wins.
- [ ] Pause and game speed as `Command`s, so every peer agrees (single player only today, `game_speed.rs`).
- [ ] Chat: `M` opens an 80-character line (other keys do nothing while typing); a toggle per other tribe plus "All"
  picks the recipients, the last one cannot be unticked, none or "All" broadcasts (rev/ui.md "Chat
  (multiplayer)").
- [ ] Document wire kinds 13-19 (`ClearSwamp`, the patrol/formation commands) in multiplayer.md "Wire format".
