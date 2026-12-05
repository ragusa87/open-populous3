# Multiplayer backlog

Open work on multiplayer. Facts: [multiplayer.md](../specs/multiplayer.md). Priority tier: 7 (see
[TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave undone.

- [ ] Network driver: send `Schedule::close_local`'s turn as `Message::Tick` every tick, feed peers' turns to
  `receive`, 2-3 ticks of delay (the schedule is done, single player only today). Exchange `Handshake` at the start
  and refuse a mismatched join.
- [ ] Desync check: send `Message::Checksum` (`GameMap::checksum`, done) now and then and compare it; nothing sends it
  yet.
- [ ] Host/join UI, lobby, reconnect; set `GameMap::multiplayer` at a multiplayer game's start.
- [ ] Pause and game speed as `Command`s, so every peer agrees (single player only today, `game_speed.rs`).
- [ ] Chat: `M` opens an 80-character line (other keys do nothing while typing); a toggle per other tribe plus "All"
  picks the recipients, the last one cannot be unticked, none or "All" broadcasts (pop3-rev-analysis.md "Chat
  (multiplayer)").
- [ ] Document wire kinds 13-19 (`ClearSwamp`, the patrol/formation commands) in multiplayer.md "Wire format".
