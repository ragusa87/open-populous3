# Multiplayer: deterministic lockstep

The original game used lockstep: peers exchange inputs only and run the same simulation. How it did it, and what it does
about slow, lost or diverging players: rev/multiplayer.md.

## Not compatible with the original's network play [ours]
Decided 2026-12-25: open-populous plays with open-populous only, over its own protocol. The original's could be spoken,
but only commands travel (rev/multiplayer.md "Turn exchange"), so a match shared with the original would need the exact
same simulation, down to each random draw. Ours does not aim at that:
- `map::Lcg` is our own generator, drawn from in our own order;
- `GameMap::tick` runs one list per kind, the original all units in one mixed pass (architecture.md "The tick",
  rev/turn.md "Order of work inside a turn");
- some rules differ on purpose (marked `[ours]` in the specs).

The original would notice within a few sync checks, send everybody back to a checkpoint again and again, then stop
checking and let the games drift apart (rev/multiplayer.md "Sync check and recovery").

## Rules for the simulation (game-core)
- No floats, no `HashMap` iteration order, no system time, PRNG = `map::Lcg` seeded by the host.
- Advance in fixed ticks, 12 per second, one per original turn (`game_core::time`); a tick runs only when all
  players' turn for it arrived.
- Commands issued in tick N are scheduled for N + delay (2-3) to hide latency.

## Schedule (`game_core::schedule::Schedule`, done)
Input never touches the map: the client issues commands to its `GameSchedule` (`units/mod.rs`), and
`run_ticks` steps the map (`GameMap::step`: that tick's commands, then the tick).
- `issue(command)`: a local command waits in `pending`.
- `close_local(now)`, before running tick `now`: the local turn of `now + delay` closes with the pending
  commands, and is returned to be sent to the peers (`Message::Tick`); once per tick, so a stalled tick does not
  close it twice.
- `receive(player, tick, commands)`: a peer's turn; a second one for the same tick is ignored.
- `ready(tick)`: every player closed it, or it is one of the first `delay` ticks after the start, which nobody
  could have sent anything for. Not ready: the client stops stepping until it is (the clock drops that time).
- `take(tick)`: its commands, players in order, each player's in the order issued.
- Single player: `Schedule::single`, one player, no delay: what was issued during a frame applies on the next
  tick; while paused it waits. A new map (new game, sandbox, level switch) starts a new schedule.
- A building plan and the orders sent with it go on the same tick: `GameMap::place_orders` gives the orders the
  plan will get once placed (`build_orders` needs it on the map).
- Dev shots (`dev.rs`) still apply their set-up commands to the map directly.
- A multiplayer game sets `GameMap::multiplayer` at its start (the original's multiplayer game flag): the mana
  reservoir then waits 50 turns, not 1000 (spells.md "Mana"). Not yet set by anything: no host/join flow.
- Desync check: `GameMap::checksum` (`checksum.rs`), a stable FNV-1a 64 hash of the tick, the random draw, the
  balance numbers (`GameMap::balance`), the heightmap and every unit (id, owner, kind, facing, position, health, action), meant to be sent as `Message::Checksum`
  now and then; a different hash for the same tick is a desync. Computed and encodable (`game-net` round-trips
  it) but never exchanged: nothing sends or compares it (no network driver).

## Wire format (game-net)
Frame: `u32 LE` length + payload. Payload tag byte:
- `0 Hello { player: u8 }`
- `2 Start { seed: u32 }`: from the host, before the first turn. The game's seed (`GameMap::seeded`): unique per
  game (the host draws it, levels store none), identical for every peer so their random draws match.
- `1 Tick { tick: u32, n: u8, n x Command }`: a player's turn for that tick, Command = `kind u8, player u8`, then
  - kind 0 `Cast`: the person it is on (`u8` 0 none, 1 + `u32` unit id), `spell tag u8`, cells as i16 x/z pairs (tag 1 Flatten, 4 Teleport and the spells cast on a point: `u16` x, z in world units);
  - kind 1 `Order` (to the shaman): `order tag u8` (0 MoveTo + `u16` x, z in world units, 1 Pray, 2 Cast, 3 Stop, 4 Campfire + `u16` x, z of the fire's centre + `u8` ring point, 5 CutTree + `u16` x, z of the tree, 6 FetchWood, 7 PickUp + `u16` x, z of the click, 8 Build + `u16` x, z of the building's stored corner, 9 Enter + `u16` x, z of the hut's stored corner, 10 Worship + `u16` x, z of the vault's stored corner, 11 Attack a unit + `u32` id, 12 Attack a building + `u32` id, 13 Board + `u32` vehicle id, 14 GetOff);
  - kind 2 `OrderUnit` (to one of the player's units): `u32` unit id, then the order as in kind 1;
  - kind 3 `PlaceCampfire`: `u16` x, z in world units (the fire takes that cell), a unit list (its guards), `u8`
    chain (0 or 1, Ctrl);
  - kind 4 `RemoveCampfire`: `u16` x, z in world units (the player's fire in that cell);
  - kind 5 `QueueOrder` (chained after the unit's current orders): `u32` unit id, then the order as in kind 1;
  - kind 6 `PlaceBuilding`: `u8` building model (`BuildingKind::model`), `u16` x, z of its corner, `u8` facing;
  - kind 7 `CancelBuilding`: `u16` x, z of a point of the plan's footprint.
  - kind 8 `Dismantle`: `u32` building id, `u8` on (1) or off (0).
  - kind 9 `CastSelf`: `u8` spell (its place in `SpellKind::ALL`).
  - kind 10 `PauseSpell`: `u8` spell as kind 9, `u8` paused (1) or resumed (0).
  - kind 11 `MoveVehicle`: `u32` vehicle id, `u16` x, z in world units.
  - kind 12 `Unload`: `u32` vehicle id.
  - A unit list below is a `u8` count, then that many `u32` unit ids; a target is a `u8` (0 a unit, 1 a building), then
    its `u32` id.
  - kind 13 `ClearSwamp`: `u32` swamp (effect) id.
  - kind 14 `SetPatrol`: a unit list, `u16` x, z in world units.
  - kind 15 `SetPatrolTarget`: a unit list, a target.
  - kind 16 `AddPatrolPoint`: as kind 14.
  - kind 17 `AddPatrolTargetPoint`: as kind 15.
  - kind 18 `ReleasePatrol`: a unit list. Kind 19 is unused.
  - kind 20 `CancelFlyby`: no extra payload (Space, skips the current flyby if interruptible, ai-scripts.md).
  - kind 21 `CancelGuard`: no extra payload.
  - kind 22 `PlaceTree`: `u16` x, z in world units.
  - kind 23 `Eject`: `u32` building id.
  - kind 24 `RevealSpy`: `u32` unit id.
  - kind 25 `OpenMessage`: `u32` message id.
  - kind 26 `CloseMessage`: `u8` delete (1) or keep (0).
  - kind 27 `DeleteMessage`: `u32` message id, `u8` by hand (1) or not (0).
  - kind 28 `SetWorldView`: `u8` on (1) or off (0).
  - kind 29 `GetOffOne`: `u32` vehicle id (its lowest-id passenger gets off, Shift + left click on it).
  - kind 30 `CallToArms`: no extra payload (`B`).
  - kind 31 `Look`: `u16` x, z in world units, `u16` heading (2048 a turn): where the player looks, for an Angel of Death
    to show itself (spells.md); never sent in a multiplayer game.
- `4 Checksum { tick: u32, hash: u64 }`: a peer's `GameMap::checksum` after running that tick.
- `3 Handshake { constants_hash: u64 }`: a peer's own `SpellBook::constants_hash()` (spells.md "Mana") - its
  `cost`/`max_charges` for every spell, the two `SpellStats` fields that feed simulation state, resolved from
  either a real install's `constant.dat` or the shared code-level defaults. Meant to be exchanged at game
  start, alongside `Hello`: two peers with a different hash would resolve a spell's cost or charge count
  differently and silently diverge mid-match, exactly the kind of mismatch `Start`'s own shared seed exists to
  rule out for randomness. A mismatch here is a fatal "cannot join: constants mismatch", never something to
  continue past. **Not yet sent or checked by anything**: there is no host/join flow or network driver wired
  up at all yet (see "To do" below) - this message and the comparison contract exist so that work can send and
  enforce it without inventing a new tag or policy once it lands.

Implemented: codec (including `Handshake`) + TCP round trip test. To do ([../todo/multiplayer.md](../todo/multiplayer.md)): host/join, sending and receiving the
turns, reconnect, lobby UI, and a driver that actually calls the handshake above and refuses a mismatched join.
