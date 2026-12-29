# Vehicles (boats and balloons)

Boats sail the water cells, balloons (airships) fly anywhere; each carries a few people. The original's
rules are in rev/vehicles.md "Vehicles" [exe]; this page says what `game_core::vehicle` does, and which
numbers are guesses.

## The object (`Vehicle`, done)
- Kept in `GameMap::vehicles`, a `Registry<Vehicle>` (typed `VehicleId`, the map's id counter).
- `VehicleKind`: Boat or Balloon. Seats 5 / 2, a hard limit (vehicle table +0x8). Mobility `Sail` (water cells only,
  all four corners sea points, units.md "Pathfinding": a shore cell with land in it is land for a boat) / `Fly` (anywhere, walls ignored). Cruise speed 110 world
  units per turn for both (`CRUISE`), whatever the slope: vehicles ignore the walking slope speed, in moving and in
  path costs (`path.rs`; a balloon flies over the ground, a boat's sea is always at height 0). Speed now (`Vehicle::speed`, `next_speed`): while its driver moves, up from
  at least 10 by ×56/32 a turn to cruise; while its driver is stopped (`driver_stopped`: a boat whose driver throws
  fire), down by ×22/32 a turn (1 below 6), standing still once at 1; 0 when not moving ("Driving: the driver is
  only a moving/stopped switch" [exe]). The original then parks at the next cell centre and sets off again on its
  driver's next move; ours holds still, still bound for its destination [ours].
- State: `Parked`, `Moving { to }`, `Sinking`, `Rising`, `Stranded` (the exe's states 1-8, without the drift to a
  resting place, state 7: [units backlog](../todo/units.md)).
- `heading` (an `angle::Angle`, from +x towards +z) follows the way it moves; the sinking pitch and the stranded
  roll live in their states.
- `altitude`: the ground under a boat (the sea's surface is 0); a balloon's `float`, which follows the terrain
  and what stands on it, as the original (rev/vehicles.md "Balloon height, look-ahead and bobbing" [exe]):
  each turn it climbs towards the highest of the ground plus what it floats over there (`hover_over`: `HOVER` 200
  over bare ground, plants, wood or rocks; `HOVER_OVER_TALL` 560 over a building, a tree, a totem head or a
  reincarnation pillar), sampled at `LOOK_AHEAD` 2, 4 and 6 × its speed straight ahead while it moves (220, 440,
  660 at cruise), never under itself then; under itself while still. The climb (`vehicle::climb`) is linear, at
  most `CLIMB_RATE` 22 up and `SINK_RATE` 16 down a turn, landing exactly on its height, with no minimum clearance:
  a fast approach can lag a lone tree or a cliff for a few turns. The original's fires and portals (also "tall
  scenery") are not modelled. A balloon turned 56/2048 (10°) or more from its destination aims at a quarter of its
  cruise (27). Drawn, its height glides between turns from where its last turn started (`Vehicle::was_at`), its
  people with it, plus its bob (client `vehicles::bob`, drawn only, phased by its id): the original adds
  `tri(counter & 15) × 128 / 256` a turn, negated on the second half of a 32-turn cycle, so a parked balloon swings
  28 units peak to peak and a moving one wobbles ±4 around its height.

## Parking and drifting (done, improvised)
- One vehicle a cell: a vehicle sent where another stands or is going stops in the nearest free cell it reaches
  (`GameMap::move_vehicle`, `berths_taken`).
- Resting places (`vehicle::resting`) [ours, after "Parking and the shore"]: a boat on a water cell next to
  land (`by_the_shore`: where people board it), a balloon anywhere but over the water. Every 64 turns (`DRIFT_EVERY`) an empty parked
  vehicle away from one drifts at speed 8 (`DRIFT_SPEED`, `State::Drifting`) to the nearest free one it reaches
  (`path::nearest_matching`): abandoned boats go back to a shore. The exe's landing flag and its time limits
  on the drift are not followed.

## Health is also an abandon timer (done)
`health` (a `Health` of max `LIFE` 5000, `VEHICLE_LIFE_*` of constant.dat) loses 1 every turn and is full again
every turn while the vehicle moves or carries anyone. So an empty, still vehicle falls apart after 5000 turns
(417 s). At 0:
- a boat on the water sinks: 8 deeper and 8/2048 more bow-up a turn (capped at 398), gone at depth 192 (24 turns);
- a boat on land (an all-land cell) explodes: a simple blast of its tribe where it stood, and it is gone;
- a balloon rises 80 a turn and explodes the same way at altitude 1024. Both fly apart, polygon by polygon, as an
  exploding building does (`explosion.rs` `vehicles_explode`).
Damage (`GameMap::damage_vehicle`, `WorldEvent::DamageVehicle`) comes only from another tribe: 50
(`blast::DAMAGE_PERSON`) each turn of a simple blast whose radius holds it, 100 (`firebolt::CELL_DAMAGE`) from a
bolt landing in its cell. As the exe, it only destroys an empty, still vehicle: a moving or manned one is whole
again every turn.
Whoever is aboard is put out where it is (`GameMap::put_out`): out of a balloon they fall, at sea they drown
(`Unit::tick`).

## Stranded boat (done)
Every 16 turns (`STRAND_EVERY`) a boat whose cell is no longer all water (Raise Land, Land Bridge...) is
stranded: everyone is put off, its health becomes 160 + a draw below 128 turns, and it keels over 8/2048 a turn to
a random side, up to 90° (`KEEL_MAX`). Water back in its cell: parked again. Otherwise it explodes when its health
runs out (13-24 s).

## Passengers (done: carried)
`Unit::aboard` names the vehicle carrying a unit, `Vehicle::passengers` its seats in boarding order (the first
drives). Each turn the map drops from the seats those dead, gone or teleported off (`sync_passengers`), and moves
the passengers to the vehicle's position. A unit aboard goes nowhere on its own and never drowns; only a cast goes
on.

## Boarding, driving, unloading (done in game-core)
- `Order::Board { vehicle }` (`GameMap::go_board`): any living person but wildmen walks to the walkable cell
  nearest the vehicle (`path::nearest_reachable`: the land next to a boat on the water by the shore) and, within `BOARD_REACH` (1024
  world units per axis, "within 1-2 cells"), gets on (`board`, `UnitEvent::AtVehicle`). Refused when every seat is
  taken (a hard limit), when it is wrecked or stranded, and when someone of another tribe is aboard. Whoever gets
  on makes it their tribe's: an empty enemy or neutral vehicle becomes theirs. A disguised spy makes it his disguise's
  [exe] (`Vehicle::owner`: its colour, and who attacks it), while it still takes his own tribe's orders and people
  (`Vehicle::commander`), and stays that colour once he is off. A brave carrying wood puts it down
  where he stood before getting on. It then waits `BOARD_WAIT` (7 turns)
  before moving off. Getting on is a jump (`Action::Boarding`, `BOARD_JUMP` = the vehicle's 7-turn wait): seated at
  once, it is drawn on an arc from where it stood to its seat. Getting off too (`Action::Alighting`): on the ground
  at once, drawn jumping down from the vehicle.
- Anyone aboard drives: a move order to a passenger (or to a shaman aboard) sends its vehicle there
  (`order_aboard`) and keeps him aboard to the end, a stop stops it; an attack is fought from the vehicle by a
  firewarrior, any other rider holds it (`Unit::riding_to`) while the vehicle takes him towards the target
  (`tend_riders`): off a balloon within `RIDER_OFF` (1040) of it on both axes, off a boat once it stops by the
  shore, then he attacks on foot (rev/vehicles.md "Vehicle passengers given an order", corrected [exe, live]; ours
  leaves out the seat swap that makes the rider with an order the driver). Other orders are ignored until they get
  off. `Command::MoveVehicle` does the
  same for a manned vehicle of the player; `GameMap::move_orders` turns a move of a selection into one per vehicle
  plus the walkers' `dispatch`. A point the vehicle cannot reach sends it to the nearest it can
  (`nearest_reachable`, `closest_point_in_cell`): a boat to the shore nearest a point inland.
- `Order::GetOff` (`GameMap::get_off`): that passenger gets off; `Command::Unload` (`GameMap::unload`, the tooltip's
  button, which also selects everyone aboard): everyone aboard. They get off onto free spots of the walkable cell nearest the
  vehicle within `UNLOAD_REACH` (1024 per axis), standing idle; nobody when there is none (`can_unload` false: a
  boat away from the shore, a balloon over the sea). Those left without a spot stay aboard.
- A click with passengers selected on walkable ground right next to their stopped vehicle (parked: a boat by the
  shore; within `UNLOAD_REACH`) gets those selected off (an `Order::GetOff` each; the others stay aboard) instead of
  moving it (`GameMap::gets_off_at`, through
  `move_orders`); anywhere else, or while it moves, the click sends the vehicle there.
- A passenger is out of reach of blasts, lightning, bolts, spotting and challenges (`Unit::in_the_open`); a
  passenger stands at its vehicle's altitude plus its seat's height, a boat's 48, a balloon's 60
(`GameMap::altitude`, `Vehicle::seat_height`; rev/vehicles.md "Vehicle huts: crew and wood trips", "Her height
aboard" [exe, live]), so a shaman casts, and a firewarrior shoots, farther from a balloon [ours: no easing while
climbing in, and the balloon's bobbing left out]. The headcount
  counts them In boat / In balloon.
- A shaman aboard casting out of range is carried towards the target by her vehicle, any tribe's alike
  (`GameMap::walk_to_cast`, `Unit::ride_to_cast`; rev/vehicles.md "Vehicle huts: crew and wood trips" [exe]), and
  casts as soon as she is within her range (from a balloon's altitude, farther); a vehicle stopped short is sent on
  (`ride_on_to_cast`). A boat stops just off the target's shore (measured on level 18); when it cannot get any
  closer she gets off and walks on to cast [guess: the original's rider drives it onto the shore and lands there].
  She casts nothing while she takes her seat (the 7
  turns of her own boarding, ours for the seat animation's countdown).
- An Angel of Death setting off near them frightens people aboard too, but they keep their seats: only the driver's
  fright shows (`GameMap::driver_panics`, rev/angel-of-death.md "Angel of Death mechanics" [exe]). A stopped vehicle
  sets off for the driver's last destination (`Vehicle::last_to`: where it was last sent, or where they got on); a
  balloon within 1040 units of it lets the driver off instead. The driver takes orders meanwhile [ours].
- Aboard, the shaman cannot cast a land bridge (it starts at her feet; `GameMap::can_cast`, the cursor shows it
  invalid), unless the player is a god (`shaman_omni`: it starts at the view). Every other spell can be cast from there [exe].

## Vehicle huts (done in game-core)
A boat hut makes boats, an airship hut balloons (`VehicleKind::made_by`). Built with wood like any building; then
[ours, from the player's description - the original's way is now traced, rev/vehicles.md "Vehicle huts: how
the hut itself produces a vehicle", [units backlog](../todo/units.md)]:
- Braves sent into a built vehicle hut (`Order::Enter`, `GameMap::join_crew`) join its crew (`work`), up to
  `VehicleKind::crew` [player]: 4 for a boat hut, 6 for an airship hut [exe, same section]. Others walk to its door.
  The crew fetches wood to its pile (`Building::stock`) like for a site, until the pile and the wood on the way
  reach the vehicle's cost: 4 pieces for a boat, 3 for a balloon (`WOOD_VEHICLE_BOAT1` / `_AIRSHIP_1` of
  constant.dat, 400 / 300, a piece being 100) - matches a [player] recollection of the same two numbers.
  Otherwise they work inside.
- Of a crew settled inside, one more goes for a piece each turn while less than half of them (rounded up) are gone, a
  lone one after 80 turns (`sends_for_wood`, `Building::crew_wait`; rev/vehicles.md "Vehicle huts: crew and wood
  trips" [exe]). No other work: with the wood on the pile and someone idle inside, the wood is spent and the
  vehicle comes out, its owner the hut's, heading away from the hut, with the first of the crew inside (lowest id)
  aboard, out of the crew (`work` cleared). The first vehicle costs the same as the others [player]. A human's crew
  goes on with the next one, a computer tribe's hut lets everyone go after each vehicle [exe].
  A boat goes on the open sea nearest the jetty side (local +z) within `LAUNCH_SEARCH` 4 cells, and waits, done,
  while there is none; a balloon just past that side.
- The hut's tooltip: its crew in the people row, the vehicle's wood in the wood row (`occupancy`), and the wood
  towards the vehicle in the bar (`GameMap::launch_progress`). Mana: none; the traced hut code never references mana, so making a vehicle
  is wood-only [exe, matches a player recollection].
- Idle crew [exe] (`GameMap::crew_step`, `mill_about`): once a member has been in, he walks to a random point `CREW_AROUND`
  (128) from the hut's crew point (`work::crew_point`: its walk-in point moved 512 along its facing, away from the
  door, for a boat hut, 1280 a quarter turn off it for a balloon hut; rev/vehicles.md "Vehicle huts: crew and wood
  trips"), stands 16-47 turns, and goes to
  the next; he is still in the crew, sent
  for wood or put in the vehicle from there. Back with wood he waits 8 turns at the door before putting it down.
- The costs are the file's [exe]: `constant.dat`'s 400 / 300 replace the exe's 600 / 1000 for the boat and airship
  huts of the build panel; only the unused second hut types keep the exe's. Not followed yet [exe]: the vehicle's
  door-relative spawn point (ours: `LAUNCH_SEARCH`).

## In the turn
`GameMap::tend_vehicles`, after the coordinators and before healing and the units (architecture.md "The tick"):
seats synced, each vehicle's turn in id order (`Vehicle::tick`, its events `PutOut`, `Exploded`, `Sunk` applied
after the loop), passengers carried.

## Client (done: drawn)
`vehicles.rs`, a `WorldView` per vehicle (`VehicleView`): the original boat or airship object (`catalog::BOAT`,
`AIRSHIP`, recoloured for its tribe and remade when the tribe changes) with the theme's material, or with
`--no-original` our own (`vehicle_kit.rs`: a plank boat with the tribe's shields and figurehead, a balloon in its colour
over a wicker basket). Turned by its heading (the original boat's bow is along its own +z), tilted by a sinking boat's pitch
and a stranded one's roll, lifted to its altitude (a balloon's hover, a sinking boat's depth below the surface),
gliding between ticks like the units. People aboard are drawn in it (`units::riding`): on their seat
(`vehicles::seat_offset`: along a boat, side by side in a basket) at its floor, the model's origin (the original
boat's waterline, its keel going below; the airship's basket floor), sitting and pedalling (`Pose::Pedal`, the
original's anim 51; the end of `SitDown` in our sheets) while it is under way (`vehicles::under_way`; still, parked or
waiting after a boarding, the pedalling holds its first frame), hoverable and clickable. Unlike a tower's lookout they are
not pulled towards the camera: the depth test lets the near side of the hull or basket hide their lower body, so
they are seen inside, not in front. Dev shots:
`VEHICLE=boat@x,z[:n]` (`;` between several), `VEHICLE_TO=x,z`, `VEHICLE_TICKS=N` (`dev.rs`).

## Client (done: orders and tooltip)
- Hover: a vehicle is under the cursor anywhere in the box around its model (`hover::HoverTarget::Vehicle`, after
  units and before wood piles), and gets the halo.
- A left click on a vehicle with people selected sends those not aboard to board it (`selection::vehicle_click`);
  with nothing selected, it selects the people aboard the player's vehicle (`crew_click`). Passengers stay
  selected; a click on the ground with passengers selected moves their vehicle (`ground_click` through
  `GameMap::move_orders`).
- Tooltip (`tooltip::vehicle_model`): its name; for the player's own its seats in a people row (a click selects
  one) and the unload button (tooltips.md "Unload button"). A vehicle hut's tooltip shows its crew, the vehicle's
  wood and its work as the training bar, blinking while wood is missing.
