# Units

- `game_core::unit::Unit`: id, owner, kind, `u16` x/z in world units (512 per cell), wrapping at 65536
  (plain `u16` wrapping arithmetic walks the torus), `facing` in eighths of a turn (0 = +z, 2 = +x), health
  (`game_core::health::Health`: integer current and max points), `motion` (`game_core::motion::Motion`: `velocity`, x and z
  in world units, y in height units, per tick, and `height`, absolute, above the sea, in terrain height units,
  while off the ground, None on it),
  `statuses` (`game_core::status::Statuses`: invisible, shielded, bloodlust, hypnotized, ghost; shield and bloodlust
  are `Timed`; each set by its own spell — Invisibility, Magical Shield, Bloodlust, Hypnotism, Ghost Army
  (spells.md) — the units sandbox also sets them directly for display), action.
- Ids: `GameMap::spawn` (or `new_id`) gives each unit an id never given before on the map (shared with buildings
  and effects), so `units` stays sorted by id and `GameMap::unit(id)` is a binary search. A unit leaves the list
  when its spirit has risen; anything holding its id then finds None, which means it has ended.
  The id is still a raw `u32` (effects and coordinators use typed `id::Id<T>`); it becomes `Id<Unit>` before the
  first coordinator kind stores one (TODO).
- Coordinators (coordinators.md): a unit takes part in one through its action (`Action::link`), one way. It leaves on
  `WorldEvent::Release`, or by itself when its coordinator's id is gone (`GameMap::release_orphans`, before the units
  tick): back to Idle (`Unit::release`). No action links to one yet.
- Movement in fixed point per tick; no floats in simulation state.
- Time (`game_core::time`): one tick is one original game turn, 12 per second (`TICKS_PER_SECOND`,
  rev/turn.md "Turns and timing"). `Tick` is a moment (`GameMap::now`), `Ticks` a length, built from the
  original's turns (`Ticks::new`) or from our guesses in seconds (`Ticks::secs`, `Ticks::millis`); a timed action
  holds a `Countdown`, which the client also reads for its animation; `Every::new(16).fires(now, phase)` is a
  power-of-two rhythm. `GameMap::run(ticks)` runs several ticks (tests, dev shots).

## Shaman (done: simulation)
`GameMap::units` holds one shaman per reincarnation site, spawned at `spawn_point()` when the map loads.
`GameMap::tick()` advances every unit; orders arrive as
`Command::Order { player, order }` through `GameMap::apply` (lockstep-safe). Casting a spell
(`Command::Cast`) also makes the caster's shaman jump.

| Action | Entered by | Behaviour |
|---|---|---|
| Idle | default, arrival, Stop | stands (healing: see "Health" below) |
| Walking { to } | `Order::MoveTo` | follows a path (see Pathfinding) at 53 units/tick on flat ground (1.24 cells/s) (slope over the next step: `slope_speed`, 1/256 factor `256 - grade*k/100` with k = 192 uphill and 128 downhill, clamped to 32..384, grade = height per cell: ~78% speed up the sandbox ramp, quarter speed up the steep hill, 1.5x down it, ground height bilinear `Heightmap::height_at`); target unreachable: the shaman stays Idle, other units are Stranded |
| Stranded { to } | target unreachable (any kind, the shaman too: rev/people.md "Stranded"); also a walker or an in-the-open attacker making less than `STUCK_MIN_PROGRESS` headway over `STUCK_WINDOW` (`Unit::stuck_watch`, `[ours]`; never an attacker within `WAITING_NEAR`, two cells, of its target: it waits its turn at a busy fight; a safety net - reported live as a unit standing still in the walking pose with no feedback, traced to `Action::Attacking`'s own `approach` having no fallback at all once its route comes back empty) | does not move, arms up (the shaman: standing, she has no such pose), still healing, until the terrain opens a path (walks again: it looks for one on each `STRANDED_CHECK`) or it dies. Every 8 turns at its own phase (`STRANDED_CHECK`, `GameMap::tend_stranded`) its grace timer grows by 7 until its tribe's ceiling (`unit::stranded_grace`: 32 for wildmen, 352 for a human tribe, 864 for a computer one: 40, 408 or 992 turns), then each check costs `STRANDED_DAMAGE` (56) life; leaving the state restarts the grace (rev/people.md "Stranded" [exe, measured]) |
| Worshipping | `Order::Worship { site }` (a click on a vault of knowledge with her selected) | prays at the vault's door; see worship.md |
| Casting { left } | `Order::Cast`, any spell cast | `CAST_TICKS` (10, the original's cast state) jump, then Idle (Teleport: then at the target, Landing); a book spell (Blast, Land Bridge) is held by her (`Unit::cast_spell`) and takes effect `CAST_RELEASE` (6) into the jump (`UnitEvent::Released`), lost if another order comes first (a fight does not cut it short: combat.md "Challenge"); without a shaman to jump it takes effect at once |
| Landing | arriving from a teleport | appears `LANDING_DROP` (256, one cell) above the target and falls ("Physics"): no orders while in the air, Idle on touchdown, 5 ticks (0.4 s) later; drawn in the idle pose at its height; a puff of dust at touchdown (`units/dust.rs`) |
| Chopping { tree, left } | `Order::CutTree`, `Order::FetchWood` (braves only) | walks to a free spot next to the tree, then `CHOP_TICKS` (20, 1.67 s, the original's countdown) of chopping, then the tree loses one size and the brave carries the piece |
| Flattening { at, left } | assigned to a plan (`Order::Build`) | `JUMP_TICKS` jump on a footprint height point, which then moves towards the site's level (buildings.md "Construction"); drawn with the jump pose (original anim 12) |
| Entering { to } | `Unit::enter` at a building's door | straight to `to` inside, through its walls, then Idle inside (`Unit::inside`) |
| Building { left } | at a site with his wood, or inside one being dismantled | `HAND_OVER` turns holding the wood before it is built in, or `BUILD_TICKS` taking one piece out. Drawn as the original (rev/buildings.md "The hammering pose" [exe]): the axe swing (anim 11, the original's hammering itself) once every 16-31 turns, seeded by its id and the swing (`art::hammer_turn`), still on its first frame in between; its sound (`0x14`) on the swing's second turn |
| Hammering | inside a site under construction with nothing to build yet, or by a plan with no height point free | until wood comes, a point frees up or it is built; counts as free (`Unit::is_free`) |
| Holding { left } | idle with a piece of wood | stands holding it for `HOLD_TICKS` (10 turns [exe]), then puts it down where he stands; any order (chained or direct) takes over and keeps the piece |
| Drowning { sunk } | ground under her becomes open sea (on the ground), or landing there after a fall | sinks `DROWN_SINK` (16) a tick, dead at `DROWN_DEPTH` (256): 16 turns whatever its health or kind (rev/people.md "Drowning"); no orders; back to Idle if land returns. Drawn sinking from the sea's surface as drawn (`ground_material::drawn_water_lift`: the `watdisp` ripple height the sea's vertices are raised by, rev/terrain.md "Water rendering (watdisp.dat)", fading out within 3 cells of land), `units::drawn_sink`, hidden once wholly under (`units::submerged`: the sprite, pulled towards the eye, is never hidden by the water itself) and while dying where it drowned; its climbing spirit rises from the surface. Faces the camera while drowning (`art::shown_dir`). A splash where it goes in, and where its drowned spirit rises; one killed in the air and landing dead in the sea splashes on landing instead, its spirit rising without one (`[ours]`, user-directed; the trace's landing routine splashes on water): its own 16-tick effect (`game_core::splash`, rev/people.md "Drowning splash"), independent of the unit after, gone at once on land; drawn (`splash.rs` [client]) as the original's animation (sprites 1304-1319) with the original files, our own foam, droplets and rings without (`[ours]`). Its two sounds (0x11, 0x2C) wait for audio |
| Attacking { target, to } | `Order::Attack`, spotting | walks to its target (a person, or a building's door), aimed again as it moves; a firewarrior stops in reach and throws (combat.md "Attacking", "Firebolts"); drawn standing, not walking, once it has not moved for `STILL_TICKS` (3) turns (`Unit::stood_still`: a thrower in reach, a crowd waiting at a busy fight; a guard on its point too) |
| Hacking { building, left, at_door } | an attacker at an enemy building | hacks at it, shaking it and wearing it down, at its door then from inside (combat.md "Attacking a building") |
| BreakingIn { building, to } | an attacker done at the door of an empty enemy building, or between rounds | walks straight to `to` inside, through its walls, without being one of its people (combat.md "Attacking a building") |
| Throwing { target, left } | a firewarrior in reach, reloaded | throws two firebolts, 5 turns, then back to its attack |
| Challenge { challenge, role } | a challenge (coordinator) | charging, shoving, waiting or shoved (combat.md "Challenge") |
| Melee { melee, place, stance } | a melee (coordinator) | to its place, on guard, striking, reeling, staggering (combat.md "Melee") |
| Tumbling | flung or rolling from a spell or a firebolt | locked (no orders, not hovered, dropped from the selection, see "Locked units"), no healing, no drowning while off the ground; moved by the physics step (below) while off the ground. Once grounded and slow enough it is up at once, back to its order, to the attack a fight put on hold, or idle (rev/people.md "Knockback and landing" [exe]: the state its kind has by default, its order kept); there is no wait: until 2026-12-29 ours held it 4-62 turns, from a first reading of person state 19, which is only the loop anyone idle stands in ("Bored poses" there). A fatal hit taken mid-tumble is held off rather than lost (`Unit::take_damage`'s own `thrown()` guard, true for the whole of `Action::Tumbling`) and catches up right there, instead of quietly going Idle at zero health. Drawn flung in the air (off the ground: followers 19, wildmen 31, shaman 61) or falling down a slope on the ground (followers 37, wildmen 47, shaman 73); the CC0 sheets show their fall meanwhile. `TUMBLE=air\|ground` in a shot |
| Whirled { by, step } | caught by a whirlwind (spells.md "Whirlwind") | locked like `Tumbling`; held on the whirlwind's spiral (`GameMap::tend_whirled`), no physics of its own, then thrown into an ordinary tumble; drawn flung |
| Panicking { away, left } | a spell (Firestorm's fireballs, Swarm's stings; Volcano's only push), or thrown out of a raided or burning building | locked out of new orders for `PANIC_TICKS` (64 turns, 5.3 s [exe]), runs at `PANIC_SPEED` (110/turn [exe]) towards a random heading `away` (`panic_heading`, any direction, redrawn only once, at the start); inside a building first, straight to its door, then out as normal. A refused step side-steps (rev/orders.md "Formations, guard posts and sidestepping" [exe]): headings 30°, 60°... 180° to one side and the other in turn (11 tries, the first side by its block count's parity), the first free one run along for (count + 1) × (try pair + 1) / 2 turns, the count growing by one a block up to 48 and starting again after 64 clear turns (`steer::Detours`, rev/orders.md "How long the way round is kept"), then its own heading again, so it slides along walls and coasts; it stands with none free. It screams all the way (sound.md). Idle once `left` runs out. |
| Dying { left, fell } | health reaches 0 | `DYING_TICKS` (1.5 s), falling down (the fall pose); `fell`: killed in the air and dying on landing, already down, so drawn lying (the fall's last frame) from the start rather than standing up to fall `[ours]` |
| Dead { left } | the shaman, after dying | lying until `REINCARNATION` (468 turns, 39 s) after the turn she dies, `REINCARNATION_DROWNED` (333) when she died in the sea, fixed whatever her tribe's mana or population: the original's, measured from the turn she is first dead (four deaths on land, with 20 or 1 other person in the tribe; 349 from going under at sea), the spirit's 467 / 332 ticks plus the death turn [exe, measured: rev/people.md "Shaman reincarnation timing"]; ours is back on that same turn (test `drowns_dies_and_reincarnates_at_the_site`). `SITE_LEVEL_LEAD` (5) turns before, a plain site's ground is levelled (`UnitEvent::LevelSiteSoon`; the original's levelling effect starts then, ours flattens at once); an animated site's build ritual levels its own after she is back. Then she reincarnates at her site at full health. Only to a tribe that still has living people: otherwise her wait ends as any spirit, gone [exe]. A lone shaman (a sandbox where she is her tribe's only person) does not come back. Her spirit leaves the body 135 turns after her death, at once when she drowned, climbs 32 turns and is gone, and so is she until then (`Unit::spirit_out`, drawn only) |
| Spirit { left, climbing } | anyone else, after dying | Two variants (rev/people.md "Death and the spirit rise", `Unit::new_spirit` [exe, confirmed]): a wildman always, anyone else only if it died in a drowning-eligible spot (the same `is_sea` test `Action::Drowning` itself starts from), gets `climbing` - `SPIRIT_CLIMB_TICKS` (32 turns, 2.67 s), a real sustained rise of `SPIRIT_CLIMB_RATE` (40 height units/turn, no gravity, no deceleration) set directly on `motion.height` and bypassing the general physics step (no touchdown, no gravity - its own branch in `Unit::tick` instead); everyone else gets the brief, stationary `SPIRIT_CALM_TICKS` (4 turns, 0.33 s) variant. Either way the unit is gone from `GameMap::units` once `left` runs out (`UnitEvent::Gone`, removed at the end of the tick). The client rebuilds its unit views and shadows when the count changes and does not glide a unit from another one's place. Drawn (`art::pose_for`, `art::shown_dir`): the calm spirit as the body lying (the fall's lying frame, VSTART 38, the shaman's 85); the climbing one in its own pose (VSTART 40, a wildman's 31), a wildman's turning 91/2048 a turn from its facing (`WILD_SPIRIT_SPIN`, over the 8 sprite directions). |

Health: 2000. Orders are ignored while drowning, dying or dead.

Health of every kind: full life and healing per kind in `UnitKind::stats` (`kind_stats.rs`). Everyone heals on
every eighth turn of the game (`HEAL_EVERY`, phase 0), whatever it is doing, fights included: shaman +32, brave,
preacher and spy +4, warrior and firewarrior +6, never past full; wildmen never. Not while in the air, drowning,
stranded or dead. Hurt to death in the air, a unit falls on and dies on landing. See combat.md "Health".

## From the levels (done)
`GameMap::from_level` spawns every person thing (kind 1) where it is placed, model = kind
(`UnitKind::from_person_model`: 1 wildman, 2 brave, 3 warrior, 4 preacher, 5 spy, 6 firewarrior, 7 shaman; 8 is the
angel of death, in no level; only 2 spies in all 41 levels), owner =
tribe (255 = none: wildmen). Shamans spawn at their reincarnation site instead (one per site, ids first). Level 10:
5 braves, 4 warriors, 4 preachers for the player, 5 warriors, 2 preachers, 4 firewarriors for green, 20 wildmen.
In the files, persons stand at a cell centre (4978 of 5271) or anywhere, and carry no extra data (no angle).
Wildmen placed around a reincarnation site are that tribe's first followers, no Convert spell needed (level 2: the
8 around blue's site; most levels place 6 or 8 per tribe this way, level 3 has 12). On a level's site (`animated`)
they stay wildmen until the build ritual's levelling disc reaches their cell (`GameMap::convert_in_levelling`:
160 world units a turn up to 5 cells, each cell tested at its corner, so the + side first; rev/worship.md
"Levelling"), then become braves of its tribe, every time the levelling runs; a round disc and no population cap
are ours. On a site built from the start (sandboxes, generated maps) those in the ring of cells around it
(`ReincarnationSite::welcomes`, 1 cell either axis) start as its braves. The conversion flash rides on each
for 8 turns, with the chime, and the brave keeps the wildman's id (the original makes a new person).
A dead follower's or wildman's spirit gone brings a new wildman to a level left nearly empty (`GameMap::
respawn_wildman`, rev/people.md "Wildman respawn and hut-growth wood" [exe]): only while wildmen and people are fewer
than the wildmen it started with and 6 a tribe, on a random free land cell, never in the tutorial.

Wildmen are neutral (not selectable), drawn with their original anims (0 walk, 1 stand, 3 sit, 31 flung, 47 down)
or else a generated figure in a hide with a mane, or the brave's rendered sheets in a hide colour.

Idle wildmen wander, fully traced (rev/people.md "Wildmen"): every 16 turns on their own phase
(`wildman::SEEK_EVERY`, rev/preach.md "Sermon and wildmen timings"), an idle one whose tree or shore rest is over looks for a tree within
`TREE_SEARCH_RADIUS_CELLS` (12, the same byte as the shore search, rev/people.md "Eating at a tree") to walk to and eat beside (`Action::Grazing { drink: false, .. }`,
`Pose::Eat`, original anim 2); failing that, a shore cell within `SHORE_SEARCH_RADIUS_CELLS` (12, confirmed) to
walk to and drink at (`Action::Grazing { drink: true, .. }`, `Pose::Drink`, anim 4) - both original-asset only,
our own wildman has both. No plant scenery (types 7/8) is modelled yet, so only trees are searched; "shore" is
`wildman::is_shore_cell`'s own neighbour-based approximation (dry, walkable, a sea cell among its 4 neighbours),
standing in for the original's own untranslated coastal-shape table - **both `[ours]`**. Beside a tree it eats
`wildman::meal_ticks` (50-99 turns, 4.2-8.3 s) and looks for a tree again only `wildman::tree_rest` (128-252
turns, 10.7-21 s) after arriving (rev/people.md "Eating at a tree"); while that rest runs only the shore search runs. At the shore
it drinks `wildman::drink_ticks` (50-99 turns) facing the sea (its first sea neighbour, straight ones first
[ours]), and looks for a shore again only `wildman::shore_rest` (116-228 turns) after reaching it (rev/preach.md
"Sermon and wildmen timings"). Between searches it strolls (`GameMap::stroll`, same section [exe]): along a random
heading for 32-63 turns, then standing 64-127, looking another way every 32; the searches go on meanwhile. Ours walks
to where that heading leads, one of 4 tries that ends on ground it can walk on, or stands [ours]. It arrives within 56 units of its shore spot, and within 120 units of its tree on both axes and eats facing
it; it gives the walk up after 128 turns (`TREE_WALK_TICKS`) or once the tree is gone, and stops eating once the
tree is gone (the original first looks in its cell for someone to "notice", state 34: not done). The walk to the
shore is given up once its spot is no longer shore or after 128 turns (`SHORE_WALK_TICKS`, state 6). No
hunger or thirst stat exists anywhere, confirmed absent: both searches only ever pick where an idle animation
plays, nothing is consumed. A wildman idling at its shore spot genuinely drowns fairly often - no special
mechanic, just the ordinary per-turn drowning check re-testing the exact fine-grained spot every turn with no
bias toward the dry side; needs no code of its own here. The original's own ambient sounds and state 16's cosmetic
prop-toggle sub-animation are not implemented (no audio engine, and not an animation table - confirmed from the
trace).

## Unit kinds
`UnitKind::ALL`: Shaman, Brave, Warrior, Preacher, Spy, Firewarrior, built with `Unit::new(id, owner, kind, pos)`.
`max_health` is the original's `LIFE_<P>` (constants.md): `kind_stats.rs`'s own `KindStats::life` is our
compiled-in default (already the traced real numbers), corrected against a real install's own file through
`Balance::units`/`Balance::apply_constants` (`GameMap::spawn`/`with_shamans`/`change_owner` - the only three
places a unit's health is ever set from its kind); wildmen have no constant and take a brave's, even once
corrected. Flat-ground `speed` in world units per tick (`Unit::speed`) is a placeholder default (`UnitKind::default_speed`), replaced by a real install's `<TYPE>_SPEED` through `Balance::speeds` when a person is made:

| Kind | Health | Speed |
|---|---|---|
| Shaman | 2000 | 53 |
| Brave, Wildman | 1000 | 53 |
| Warrior | 1800 | 47 |
| Preacher | 1100 | 47 |
| Spy | 600 | 60 |
| Firewarrior | 700 | 50 |

Each walk rolls its own pace once, that speed to 125 % of it (`Unit::pace`), and a bloodlusted person walks twice as
fast (rev/people.md "Walking speed" [exe]).

Every kind walks, prays, heals, drowns and dies like the shaman, and has its own work on top: braves build and gather
wood (`work.rs`, `wood.rs`, "Wood" below), the fighting kinds melee (combat.md), preachers convert (combat.md
"Sermon"), spies disguise and set fires ("Spies" below), firewarriors throw fire (combat.md "Firebolts"); followers
are trained into the other kinds in the training huts (`training.rs`, huts-and-training.md). Only the shaman reincarnates (the others fall, their
spirit rises, and they are gone: `Spirit`). `Command::Order` and spells go to the player's shaman (`GameMap::shaman_of`),
`Command::OrderUnit` to any unit. Sandbox > Units (`GameMap::sandbox_units`): flat island, the player's site and
shaman, three of each other kind in columns to the west, one of each for tribe 1 (red) in a row to the east (all in
view of the starting camera), a pond to the north.

## Chained orders (done: `Unit::queue`, `Command::QueueOrder`)
Any order to any unit can be chained after its current action and the orders already chained (Ctrl + click on the
ground or a camp fire, Ctrl + P / X; later the game itself, for tasks). The queue advances when the unit is idle:
each tick, an idle living unit starts its next chained order still valid (`GameMap::still_valid`: every order
today; task orders will check their task). A unit idle with nothing chained starts a chained order at once. A
direct order (`Command::OrderUnit`) replaces the chain; dying clears it. A brave working on a plan or a building under
construction finishes it before his chain goes on (`GameMap::is_building`). Open-ended actions end with their
target: going round a camp fire is endless (a tended fire never goes out) until the player puts the fire out,
then the chain goes on; praying will be at a totem and end when it is gone (today it never ends on its own).
Internal moves (stepping off a taken spot on arrival, a fire put out) use `Unit::start`, which keeps the chain.

## Order slots in the original
rev/orders.md "Command groups" [exe, fully traced]: the original's per-unit order queue is not our
`Unit::queue` (one `Vec<Order>` FIFO of future player-given steps, cleared by a fresh direct order). It gives a unit
one exclusive **primary** order, used only by self-issued autonomous behaviour (auto-attack/auto-scan: only 5
functions in the whole exe touch it), which outranks the secondary orders while both are set without erasing
them, plus 8 independent **secondary** slots. A fresh direct order (move, attack, ..., all 8 "give an order" entry
points) wipes everything and lands in secondary slot 0, which in solo play matches our "a direct order replaces the
chain". Patrol points fill the secondary slots one by one ("Patrol orders" below). Guard control is not a separate
controller either: it is the same move/attack orders across a unit's slots (coordinators.md, model 10).

## Interrupted, not forgotten
The original's state transitions have no generic "forget your plans" step: the hook called on every transition is
a no-op and the entry hook only runs the new state's own entry case; a fight never releases a participant's command
group; a throw, panic (state 26) and on fire (state 31), read start to finish, never touch the unit's order/command-group
slot (rev/combat.md "Resuming a fight cut short by a push", addendum [exe]). So a panicking or burning
person resumes what it was doing afterwards. Ours: `Unit::fling`, `Unit::whirled`, `Unit::panic`, `Unit::catch_fire` and the start of `Drowning`
share one rule, `Unit::interrupt`: the order queue, patrol list, work assignment and "go do X" targets stay; the walk
it was on is remembered (`resume_walk`) and taken up again, planned from where it ends up, when the panic, burn or
drowning is over (`go_idle`, which already resumes fights: `resume_attack`, combat.md "Melee"); a cast jump in
progress is lost, and its spell unless it was walking to cast it [ours]. A new order forgets the walk. Earlier ours
called `drop_plans()` on panic and fire (everything forgotten) and drowning reset only `teleport_to`/`spell`.
Burning kills ours within 32 of its 70 turns (`BURN_DIVISOR`), so only panic and a drowning cut short by land
coming back resume in practice. On fire (`Action::OnFire`, rev/fire.md "Blast panic flag and
burning people") it runs at panic's speed (110) but towards a fresh random heading every `BURN_TURN` (8) turns
(`GameMap::tend_burning`), loses `LIFE / 32` a turn (half that under bloodlust), screams and smokes; nothing puts it
out. A ghost is gone as it catches fire.

## Formations (done: `formation.rs`)
The original's internal models 10/1 and 10/6 are a formation system (rev/orders.md "Formations" and
"Formations, guard posts and sidestepping" [exe]), not Preacher Attract: a block of walkers marching straight behind a
leader. It forms on the way, not at the order, and breaks up near the end, each member walking the rest alone.

**Membership: always exactly one person kind per formation, never mixed** (rev/orders.md "Formation
membership: exact type match, never mixed" [exe]). A brave only ever joins or forms up with other braves, a
warrior only with other warriors, and so on - whether joining an existing formation or being swept into a brand
new one, the match is always the exact same person kind (brave/warrior/preacher/spy/firewarrior/shaman), never a
looser category, and never the leader's or controller's kind alone. A disguised spy is matched on its real kind
and tribe, never on the tribe it is disguised as. A "mixed" block the player remembers seeing (braves and warriors
together) is several same-kind formations seeded from the same move order, starting the same turn and marching to
the same destination side by side - never literally one shared group. When several units given one move order end
up forming a brand new group (no compatible existing one nearby), they are all enlisted together on that same
turn, not one at a time as each clears its own cooldown. The whole group then marches at one fixed speed set once
at creation from whichever member became its leader - never a real issue, since every member necessarily shares
that leader's exact kind (and so its speed) by construction.

As traced, and ours (`formation.rs`, `GameMap::tend_formations`, before the units' own turn):
- **Who:** a tribe's person on a plain move order, walking out in the open on the ground (the original's "wants
  formation" order kinds; ours: the plain move only, `Unit::plain_walk`). Not a wildman, never an angel.
- **Joining:** a walker in none, that has walked 24 turns and whose 24-turn cooldown is over, tries once (every try
  starts the cooldown again). The first formation of the list of its tribe and kind whose point is closer than
  2104 on both axes, heading within 113/2048 of its own heading to its target, with a free slot decides
  (`Formation::try_join`): the walker takes the lowest free slot (index below 11) only if that slot is no farther
  from the formation's destination (its first leader's, `Formation::target`) than the walker is from its own, 64
  squared units of slack; a walker ahead of the block never falls back into it. Else it makes one with every
  walker of its tribe and kind in rings 0-3 of cells around it heading the same way: with 2 or more, the one
  closest to its own target leads from slot 0; the point is where it stands, the heading its own, fixed; the speed
  its kind's SPEED + SPEED/16, fixed; the others take the next slots the same turn in ring-scan order round the
  walker that triggered it (ring by ring outward; within a ring ours goes in list order), up to 11 members.
- **The leader** is whoever holds slot 0 (`Formation::leader`), never stored. After a drop each column (slots c,
  c+3, c+6, c+9) closes up front to back; with slot 0 still empty, slot 1, else 2, steps into it and its column
  closes (`Formation::close_up`). The point, heading, destination and speed stay the first leader's; the point
  waits until the new leader, a row behind, reaches it (within 72).
- **Slots** (turned to the heading, slot 0 the point, the leader's): a grid of 4 rows of 3 (rows 0/288/576/864
  behind, columns centre and ±288), or a wedge in units of 128 (the tip, arms (±1,-1) to (±3,-3), back row (0,-3),
  (±1,-3), (±2,-3)). The grid lasts 32 + rand&31 turns, then a 1 in 8 draw gives the wedge for 64 turns, back to
  the grid for 24 + rand&7.
- **Marching:** when the leader is within 72 of the point, the point moves on by the speed along the heading. A
  member within 72 of its slot moves at the formation's speed if the leader is in place, else waits; further away,
  it hurries straight at its slot at its own SPEED x 1.5, whatever its route says.
- **Leaving:** a member leaves when it is gone or off its walk (a new order, arrived, blown, thrown), within 568 of
  its own target on both axes, heading more than 113 off the formation's, more than 2048 from its slot, or
  sidestepping; it walks on alone after a 24-turn cooldown. One member left: the formation dissolves.

Ours where the trace is silent or ours lacks the piece:
- In practice the block peels off from the front as each leader comes within 568 of its target (seen live).
- Live (rev/orders.md "Formation membership: exact type match, never mixed" [measured]): braves and warriors sent
  together made two formations on the same turn, one per kind, 23 turns after the order (the 24-turn walk gate).
- **[guess]** A walker whose route leads elsewhere first (its next point more than 113 off the way to its target: round
  a bay, a cliff) joins none and makes none (`formation::on_course`). A formation marches straight at the target, so
  it led such walkers back into the bay, let them go there, and took them again as they came round, for good.
- **[ours]** Ours has no sidestep search: a led step refused (a building, a cliff, the sea) lets the member go, and
  it plans its own route from there.
- **[ours]** A formation tells each member how to move every turn (`WorldEvent::Led`, a `formation::Lead`), used
  by that turn's step in place of its route; a member keeps its own order and target throughout. A group move
  order still gives each walker its own standing spot near the destination (`slots.rs`), where it ends after the
  formation breaks up. A formation is its own typed list, not a `Coordinator` (coordinators.md).

The debug overlay (`F4`, `debug_overlay::formation_marks`) draws each formation in its shape's colour (grid or
wedge): its point with an arrow along the heading, a big ring round the leader, each member's slot (faint, with a
line from the member, while it hurries there), and a fading ring round a walker waiting out its cooldown.
`MARCH=x,z MARCH_TICKS=N` sets up a shot of the player's people marching.

## Patrol orders (done: `game_core::patrol`, `game_core::hidden_point`)
A unit, or several selected together, can be given up to **8 patrol points**
(`Ctrl+Alt + left click`, shortcuts.md) instead of one destination, as long as at least one unit is
currently selected. Once more than one point is set, the unit cycles through them forever — arrive
at point 1, move to point 2, ... point N, then back to point 1 — a continuous loop, not a one-shot
sequence. With a single point set this reads as a stationary guard post; with several, a
back-and-forth or circuit patrol.

Simulation: `Unit::patrol` (a `patrol::PatrolQueue`, separate from the chained-order `queue`), ids
shared through `GameMap::patrol_points`/`hidden_points` (`Registry`s, minted by `new_patrol_point`/
`add_hidden_point`); `GameMap::advance_patrols` (next to `start_chained`, `GameMap::tick`) moves a free
patrolling unit on to its next point, `prune_patrol_points`/`prune_hidden_points` (next to
`release_orphans`) drop what no living unit's patrol still references — no reference count, derived
fresh every tick the same way `coordinator::participants` is. `Command::SetPatrol`/`SetPatrolTarget`
(first point)/`AddPatrolPoint`/`AddPatrolTargetPoint`/`ReleasePatrol` carry the whole group in one
command (not one per unit like other orders: the point they mint is shared, minted exactly once).
Client: Ctrl+Alt+click (`units/selection.rs`'s `patrol_click`, gated by a `PatrolSession` tracking
whether the current selection already started a sequence) and `N` (`Shortcut::ReleasePatrol`); the
debug overlay (`F4`) draws a patrolling unit's route and points.

- **The first point of a new sequence replaces everything**, exactly like any other direct order:
  it clears whatever the unit was doing before starting the new one. Every point added after that
  **appends** instead — the one exception, across every order-giving path in the original, to "a
  new order always replaces the old one."
- **"First point" is tracked per tribe, not per selection — a real quirk to reproduce.** How many
  points have been placed so far is one running count for the whole tribe, not reset just because
  a different unit or group is now selected. So setting a single new point on a freshly-selected
  group does not reliably start a fresh sequence at point 1 unless the sequence was explicitly
  released first (below) — it continues wherever the tribe's own counter currently stands, even if
  that has nothing to do with the newly-selected units' own prior orders.
- **A dedicated "release" command resets that counter to zero** (`N`: release the held followers,
  shortcuts.md) — the only way the count returns to the start, clearing the way for a genuinely
  fresh sequence.
- **Any ordinary direct order cancels the whole sequence for that unit.** Moving, attacking,
  entering a building, or giving any other normal order to a unit mid-patrol wipes its own patrol
  points outright, the same as it would wipe a single standing order (this does not touch the
  tribe-wide point counter above, which only the release command resets).
- **Each point is an ordinary move or attack order — nothing patrol-specific happens at a point
  itself.** Clicking open ground sets a **move** point: internally, a permanent, invisible marker
  is placed at that exact spot and the point targets the marker, so the order machinery never
  needs to special-case "a bare position" versus "a unit" — every point targets *something with an
  id*. Clicking a unit instead sets an **attack** point: it reuses the same order the game's
  ordinary "attack as a group" command uses, so the unit (or every unit sharing that point) tries
  to fight whoever was clicked when the circuit reaches it — not a passive escort or follow. A
  failed attempt (target unreachable, gone, etc.) does not give up and move on: it keeps retrying
  every tick for as long as the circuit sits on that point.
  **The original has them too** [community: https://wiki.popre.net/Patrolling "Quick Patrol", its Hotkeys page, and
  the user]: followers selected, Ctrl+Alt held, a click for each of up to 8 points, which they go round in a cycle; a
  Ctrl+Alt double-click keeps them on that spot, jogging in place; one click makes them circle the point (told by a strategy guide, seen in a search summary only). Clicks on several guard posts chain the same way. The analysis
  (rev/orders.md "Formations, guard posts and sidestepping") found the 8-slot queue filled only by building plans and
  guard posts, the latter never done so that units hold the first: how the Ctrl+Alt click reaches it, and what moves
  them on, is not found yet ([tick backlog](../todo/tick.md) "Patrol points"). Ours: they cycle, stand on a single
  point, and stay on a double-clicked one [ours: standing, not jogging]. An attack point is [ours].
- **Points set on a group of selected units are shared, not copied — and this isn't special to
  patrol points.** Every order the game issues, to one unit or a hundred, is always a reference to
  one shared, reference-counted record — ordering one unit alone still creates one of these records
  for just that unit. A patrol point is the same mechanism, just occupying one of several slots
  instead of the usual one, and (when set on several selected units at once) referenced by every
  one of them. Reference-counted in the ordinary way: giving one member of the group a new order
  only drops that unit's own reference; the rest of the group keeps patrolling via the same
  still-alive record, unaffected, and the record itself only goes away once every unit ever pointed
  at it has moved on.
- **A patrol fights together** [ours] (`GameMap::patrol_joins`): when the ordinary look (`spotting::spot_enemies`) sends
  one of them at an enemy, every other fighter sharing the point it goes to, still walking or waiting, goes for the same
  one, however far behind; each goes back to its round after its fight. Not for guards round a cell (a guard post's
  points), who each keep to their own look as in the original. The original's own way is only partly traced: a patrol
  walks as an ordinary Formation, and those get a periodic "is there a nearby enemy" scan, whose outcome was never
  confirmed; not reproduced.

## Guard the shaman (done: `game_core::guard`, `GameMap::go_guard`/`tend_guards`)
`G` (rev/ui.md "Guard the shaman", fully traced): with followers selected, each non-shaman one escorts
the tribe's shaman continuously (`Order::Guard`, `Action::Guarding { shaman, slot, to }`), then the selection
clears (auto-deselected, matching the original). More than `GUARD_RANGE` (824 units
[exe]) from her on either axis, a guard walks to where she is, and looks again every 4 turns: it sets off anew when
the point it walks to is 440 or more from her (`guard::CATCH_UP_EVERY`, `CATCH_UP_OFF`, `Unit::catch_up`; rev/ui.md
"A guard's own look" [exe]); within range, it circles her instead (`GameMap::tend_guards`/`Unit::retarget`), each guard at its own fixed point on a ring around her that keeps turning, one way round (`ORBIT_RADIUS`
200 and `ORBIT_PACE` 35 units a turn along it, a lap in ~36 turns, about half a walk: measured live, rev/ui.md
"Guard the shaman"; further rings `RING_GAP` 150 out at the same pace, ours). The original has no orbit coded: its
ring is a side effect of its person steering chasing a point inside the ±824 box (which of two steering rules makes
it is not settled), measured for one follower only; ours draws the measured ring directly
(`crate::guard::orbit_point`, `[ours]`, not traced - several guards drawing superposed at her exact position,
reported live, is what this replaced). Circling needs no path: each tick the guard re-aims at its point and steps
straight at it (`Unit::escort`), so it follows the turning ring smoothly instead of walking cell-sized legs; only a
blocked step (a building's corner, a cliff) plans a path round it, followed to its end [ours]. `slot` assigned once at `GameMap::go_guard` and never reshuffled while it
keeps guarding, so one dropping out or a new one joining never shifts anybody else's spot. The order ends (Idle) the moment
she boards a vehicle or goes into a building [exe], and none is taken while she is in one; nor by a unit aboard a
vehicle [ours]. A guard never reports
itself done on its own while she is alive; stops (back to Idle) once she is not. `G` with nothing selected, or
with only the shaman selected, instead stops every one of the player's own units currently guarding
(`Command::CancelGuard`, a tribe-wide scan rather than a per-unit order, since the original does not name which
units are guarding either).
Any other direct order given to a guarding unit cancels it like any other action (`Unit::can_take_orders`'s own
default). Bound to `G` in the original keymap; dev mode uses Shift+G instead, since plain `G` there is already
the cell grid toggle (`keymap.rs`, `shortcuts.md`).

**Live-tested and disproven**: the shaman is NOT protected or untargetable while guarded - she joins the same
fight ring as her guards once a fight starts nearby, through the ordinary auto-attack/melee-join rule already
covering everyone nearby, not a dedicated protection mechanic. No code needed for this; it already falls out of
existing combat behaviour.
The original's guards defend her only through their own ordinary look (rev/ui.md "Guard the shaman", "A guard's
own look" [exe]): guarding keeps a guard's full sight, round itself (brave and warrior 5 × 5 cells, a spy never),
for any enemy person, not only her attackers; a hit is an ordinary attack taken on top of the guard order, which
comes back once the fight is over (the guard walks back to her). Ours does the same (`spotting::sight_now`,
`Unit::guard_after_fight`).

## Spies (done: `game_core::disguise`, `arson`, `ai_spy`; client `units/spy.rs`, `hud/disguise.rs`)
rev/orders.md "Spy disguise and infiltration", "What un-disguises a spy", "Arson".

**Disguise** (`Statuses::disguise`): the tribe a spy passes as and a settling countdown, `SPY_DISGUISE_DELAY` (63
turns [exe], `Balance::spies`, read from `constant.dat` when installed; clamped to 63, a 6-bit field). While it
settles the spy still counts as its real tribe everywhere; once settled it counts as the disguise tribe
(`Unit::counts_as`) and every automatic look for an enemy skips it (`Unit::fools`): spotting (also towers and
firewarriors), a preacher's sermon (so a settled spy disguised as the preacher's tribe cannot be converted; one still
settling, or passing as a third tribe, can), the Angel of Death's hunt, the computer's defence, spell and attack
targets. Explicit orders still go by the real tribe: a player can always attack a disguised spy by hand.
- `Order::Disguise { tribe }`: a queued unit order like any other (one per selected spy), ignored by anyone but a
  spy, never interrupting what it does. Ordering another disguise, even switching from a settled one, undisguises it
  at once and restarts the full countdown; disguising as its own tribe drops it.
- The player clicks one of the other tribes' squares under the mana strip, shown while a spy is selected (theirs
  skipped, in tribe order: shortcuts.md).
- Colours (`Unit::shown_owner`), in the 3D view the same for every viewer: blinking between its real and
  disguise colour every 2 turns while it settles, then the disguise (the original's minimap alone shows other
  tribes its real colour until it settles: ours too, and the planet view, `Unit::map_owner`).
- Look (`Unit::shown_kind`): every other tribe always sees a plain brave (its art, poses and idle flavor), disguised
  or not, settling or not, setting fire included (anim 17 without the outfit); its owner sees its spy
  (rev/orders.md "Spy disguise and infiltration", "Look").

**Reveal** (`Unit::reveal`), and nothing else ends a disguise:
- an attack order aimed at it, the turn the attack starts (`GameMap::go_attack`, spotting's own too);
- a blow, a firewarrior's bolt or a swarm's sting (`GameMap::damage`); a spell's blast or lightning does not;
- hypnotism, both ways (a change of tribe clears every status);
- another tribe's spy on its cell, every 4 turns, both unmasked (no alliance check);
- a computer tribe catching spies passing as its own (below), `GIVE_UP_AND_SULK` (its own spies), arson's own
  checks (below);
- the player's select click on an enemy spy passing as one of their own (`Command::RevealSpy`), with or without a
  selection; with fighters selected the click is an attack, which reveals it too. Hovering one shows the reveal
  cursor (`CursorLook::RevealSpy`, our own punch badge). Never while it settles: it is an ordinary enemy then.

**Arson** (`Order::Arson { building }`, `Action::Arson`, arson.rs): the computer's own order, and what a spy's
attack on a complete enemy building does (user-confirmed in play: it never hacks at the door like other fighters; the
original arms it for a selection of spies only, rev/orders.md "Arson"). The original's spy never goes in: it lights
the building from outside its back wall and stays there. The spy walks to the middle
of the building's back wall, opposite the door, wherever it comes from (`GameMap::arson_spot`, as the original's
one flagged wall cell, rev/orders.md "Arson" substate 0; the original stands on it against the body, ours
just outside the walls; the door when that is not free ground; a spy that cannot get closer starts from within a
cell of it, as a second spy on the same building stands beside the first, ours holding one person per standing
spot `[ours]`),
crouches facing it the whole time (the original's turn away while the firebrand flies is dropped: user-confirmed),
aims 10 turns, winds up 24 with the firebrand, then leaves it burning on the middle of that
wall (`EffectKind::Firebrand`, 64 turns, drawn as a small standing flame: user-confirmed in play; the original's
own effect flies at 80 units a turn, its sprite not identified), and 8 turns later the building itself catches
fire lit by the spy's real tribe (`GameMap::set_fire`, as lightning: its flame at the building's centre, user-confirmed), then it lingers 24,
still crouched. Pose: `Pose::SetFire`, anim 17 with the original files, its frames 0-4 (striking a light, bending
down) over the aim, then only the crouched 5-10 looping (11 stands back up: never shown, user-confirmed); our art has
the spy's own, for every viewer (unit-art.md "What the game plays differently with them"). A genuine member of the tribe
it passes as standing at the door while it aims or winds up unmasks it and ends the order; once it burns, the owners may
notice (`GameMap::noticed`, as the original, "Arson" substate 4): a roll under the building owner's
`SPY_DISCOVER_CHANCE` (0 for a tribe without a computer player: never), only for a human player's spy and never
in a multiplayer game, unmasks it. A fight only interrupts
it: back on its feet, it starts over, until the building burns or is gone, it dies, or gets another order.
A site under construction gets the ordinary attack, spies hacking at it like anyone (rev/orders.md "Arson" [exe]). A spy
in a mixed selection still sets a complete building on fire (kept: user-confirmed in play), where the original's then
hacks at it with the others.
**Trees** (`Order::BurnTree { tree }`, `Action::TreeArson`; the original's kind 13): a click on a tree with wood, spies alone
selected (`GameMap::cut_orders`), sends them to burn it: up to a free spot by it, the same aim, windup and firebrand,
then it catches fire (`Tree::ignite`). They keep their disguise [ours: not traced].

A human player's spy sets fire only when ordered to, one building or tree per order: idle, or done with one, it never
picks another (user-confirmed). Only a computer tribe's do, below.

**Computer tribes** (ai_spy.rs): with `STATE_SABOTAGE` on, every 64 turns, idle spies up to `MAX_SPY_ATTACKS` out
at once (concurrent sabotage raids, one spy each, as the original) are each sent against a random building (walls
excluded; ours also skips what cannot burn) of a random enemy tribe, redisguised as that tribe
(`GameMap::ai_raid_target`, rev/orders.md "Arson", sabotage raids). Every 64 turns, on the turns where
`(tribe + turn + 1) & 63 == 0`, and only with `STATE_DEFEND_BASE` on (rev/orders.md "Spy discovery cadence"; not
`SPY_CHECK_FREQUENCY`, an attack party's re-disguise period; ours runs the whole check on that turn, the original
over a few turns, one enemy tribe per turn) each computer tribe looks for spies passing as its own inside its settlement area (`GameMap::in_settlement`: within 10
cells of one of its buildings, or its `SET_DEFENCE_RADIUS`'s 4/6/8; read live, the original stamps it every 128
turns): caught by a `SPY_DISCOVER_CHANCE` percent roll (45 by default, the live value) or for standing idle longer
than `ENEMY_SPY_MAX_STAND` turns (255), unmasking every spy passing as it in the 3 × 3 cells around the caught one
(rev/orders.md "What un-disguises a spy"). A human tribe never runs this check. The spies of an
attack party burn up to 10 buildings of the attacked tribe one after another, the target first then the nearest
within 12 cells of it [guess: how the original fills its list is not traced], and take that tribe's look again every
4 × `SPY_CHECK_FREQUENCY` turns of the attack, never at 0 (`ai_spy.rs` `ai_tend_party_spies`, rev/orders.md "Arson").

## Wood (done: braves only)
- A brave carries at most one piece of wood (`Unit::carrying`, 0 or 1).
- `Order::CutTree { tree }` (left click on a tree with braves selected, `GameMap::cut_orders`; other kinds
  sent along walk next to it): each tree takes as many braves as it has wood (`GameMap::tree_claims`: braves
  chopping it or walking to it); one with no wood to spare sends the brave to the nearest tree that has within
  `REFIND_CELLS` (8). The brave stands on the free spot by the tree nearest to him, chops (`Action::Chopping`,
  `CHOP_TICKS` 20 turns), takes the piece.
- `Order::PickUp { at }` (left click on a wood pile, `GameMap::wood_at` / `pick_orders`): each brave with empty
  hands walks onto the nearest piece within `PICK_RADIUS` (3/4 cell) of the click that nobody else is fetching
  and takes it (`Action::PickingUpWood`, `PICK_TICKS` 3 turns, drawn with the chop pose); the others walk next to
  the pile. Both countdowns are the original's `CHOP_TIME`, 20 at a tree and 3 at a wood pile (rev/economy.md
  "Chopping"): a countdown from the brave's arrival, not a global turn rhythm.
- `Order::FetchWood`: the nearest wood, a piece on the floor nobody is fetching (walk onto it, pick it up) or a
  tree with wood to spare; the floor wins ties. Tasks will chain it before reassigning the brave to themselves
  (huts-and-training.md, buildings.md); he then works with the piece he carries.
- Wood is put down only when the brave is idle, where he stands, after holding it 10 turns (`Action::Holding`, the
  standing-with-wood pose): with nothing chained, a cut piece lands by its tree; chained after a move, at its end. Any order keeps the piece (no drop on a new order). A dead brave drops
  it where he fell; carried into the sea it is lost. Already carrying, a brave ignores `CutTree` / `FetchWood`.

## Inside buildings (done: `Unit::inside`)
A unit is inside a building when it walked in by the door (`Unit::enter`) or stood where the building's walls went
up. Inside, it is not drawn while it stands there; any walk first takes it straight to the door, then on its
route (units.md "Pathfinding", buildings.md "Walking around buildings"). A teleport takes it out.

## Worshipping the shaman (done: `game_core::kneel`, client `units/worship.rs`)
As the original (rev/people.md "Worshipping the shaman", person state 19 sub-state 9 [exe]): a sub-state of
standing idle (`Unit::kneeling`), so the follower stays `Action::Idle`, selectable and orderable, and any order
ends it; no shuffle or bored pose meanwhile. Every 8 turns at her own phase (`kneel::RECRUIT`), whatever she is
doing, a living shaman (not a ghost) recruits one follower of her tribe standing idle on the ground in the 3 × 3
cells around her own (`kneel::recruitable`: any follower kind, a ghost too, not aboard a vehicle); while she stands
freed at a fallen prison's door (`Action::Freed`, worship.md "Prisons"), everyone there at once (the original's cap
of 200). Correction (2026-12-13): this section said the cap of 200 applied while she stood idle at her reincarnation
site; rev/people.md corrected that reading on 2026-12-08 (the cap belongs to person state 42, the imprisoned
shaman, sub-state 5: her wait outside a removed prison), and the code now follows it. Recruited, it turns to face her, again
every 4 turns at its own phase, and every 32 turns stays only while a shaman of its tribe is within 2360 units (4.6
cells) on both axes, else stands up. Drawn in the Pray pose (original anim 8, kneeling; ours: `pray`) facing
where it faces: one arm cycle, then a still hold of 4-11 turns seeded by its id, again (`worship::prayer_frame`;
the original draws the hold from a second, cosmetic generator). Wildmen and the shaman never kneel.

## Standing slots (done: `game_core::slots`)
- Each cell holds 3 x 3 standing spots (`PER_CELL`, about a third of a cell apart: a unit's width).
- A unit never stops on a spot taken by another living unit (where it stands, or where it is walking to) nor
  in a visible tree's cell (a tree takes all its spots): `GameMap::taken_spots`.
- Moving one unit or a group (`GameMap::dispatch`, used for left clicks on the ground): the free spots around the
  target that a walker reaches from it (no crossing water or cliffs, within 12 cells) are taken nearest first,
  each by the closest unit not yet placed (ties by id); the unit on the target spot goes exactly where clicked,
  the others to their spot's centre: a group stands packed shoulder to shoulder. One `Command::OrderUnit` per
  unit, so lockstep peers get the same orders.
- Arriving (end of a walk, or landing from a teleport) on a spot taken meanwhile: the unit walks on to the
  nearest free spot (`GameMap::tick`); not a wildman, whom Convert may just have sent inland to be taken there.
- Standing idle (`game_core::idle`, rev/people.md "Bored poses"): a follower (not a wildman) idle on the
  ground with nothing lined up: every 32 turns on its own phase (its id) a roll gives a shuffle at 13/32 (it turns
  ±135°, 3 eighths, on the spot in one turn, + for an odd hold and - for an even one, `idle::turned`, then stands
  still for the 4-31 turn hold, still `Action::Idle`, standing pose; the new facing stays) or a bored pose at 3/64
  (the client's `units::art::bored`, which wins over the shuffle). Anything but Idle ends the hold.

## Pathfinding (done: `game_core::path`)
- Walls: walkers never cross a building's walled cells (`path::Ground`, buildings.md "Walking around buildings").
- `path::Mobility`: Walk (land, not open sea = cell whose 4 corners are sea points, `unit::is_sea`; a sea point is
  one at sea level with its 8 neighbours at sea level too, `Heightmap::is_water`, rev/terrain.md "Sea, shore
  and land"; not a cliff = a cell edge rising more than `MAX_CLIMB` 300; ~5.5% of the original levels' land), Sail
  (boats: open sea cells only; walkers board from the land next to them), Fly (anywhere, balloons). Every person walks. A* on the 128² torus, 8 neighbours, no diagonal past an
  impassable side cell, ties broken by cell index (deterministic).
- Fastest, not shortest: a step costs its walking time (100 straight, 141 diagonal on flat ground, divided
  by `slope_factor` of the rise between the two cell centres, the same rule as walking), so a walker goes
  around a hill or along its flank when climbing is slower (sandbox hill: around beats over). Vehicles
  ignore slopes. Heuristic: distance at the top downhill speed (never overestimates).
- The cell path is straightened into legs (start, turning points, exact target): a leg is kept when every
  cell it crosses is passable (exact grid traversal, both side cells where it passes through a corner),
  it is at most 24 cells long, and walking it (slope sampled every 64 units) is no slower than the cells
  it skips (+5%).
- A ground change (spells, editor, site levelling, a new wall) does not make anyone replan, as in the original
  (rev/spell-effects.md "Terrain changes: what reacts": a person only clears its "ground moved" flag). A walker,
  attacker, guard or vehicle keeps its route (`Unit::planned`, cleared by a new order, a retarget, a queue move). A
  stranded unit tries again on its own `STRANDED_CHECK` (every 8 ticks, phased by id). Given up: a walker under way does
  not take a shortcut that opens behind it (a land bridge cast mid-walk), a new order does; an attacker with no way to
  its target waits for the target to move a cell.
- A walker's refused step (water, a wall, a cliff) side-steps (`Unit::walk_towards`, `steer::Detours`, rev/orders.md "How
  long the way round is kept" [exe]) and keeps its route; a block after more than 64 clear turns asks for a new one.
  [ours]: it plans again, cell by cell, when the next waypoint can no longer be stood on or no side is free. Queues,
  far attackers and vehicles still plan again on a refused step.
- A route keeps 23 waypoints (`ROUTE_WAYPOINTS`), the rest planned from the last one [exe]. A walker goes on to the next
  within 224 per axis of one (`WAYPOINT_NEAR` [exe]), when the way there is clear from where it is [ours].
- An attacker within 8 cells per axis of its target steers straight at it with no route, side-stepping
  (`Unit::close_in`); farther, or after 8 blocks close together, it takes a route [ours: the original's attack orders on a
  place or a building, and those people give themselves, never plan one; ours are also given across the map, by the
  computer]. A guard near the shaman does the same (`Unit::escort`).
- The original (rev/people.md "Route planning and following" [exe], traced statically) plans differently:
  - **No A\***: a greedy straight-line walker on the half-cell grid (4 neighbours, no diagonals) that follows a
    wall both ways when blocked, tried first over gentle ground only (quarters with spread <= 210,
    `WALK_ALT_DIFF2_SHALLOW`) and over all walkable ground (384) only when that fails; no per-step cost, no
    shortest-path guarantee. Our A* stays `[ours]`.
  - How a route is followed is the original's, above.
  - A failed search's (from cell, to cell) pair is cached for 16 turns (8 entries, the oldest replaced): any
    search between the same two cells meanwhile fails at once, and a unit with no route heads straight at its
    destination and becomes Stranded.
- As the original (`path::searched_cells`): a walker's search keeps to gentle ground first (cells with a quarter
  spreading at most `walkable::WALK_ALT_DIFF2_SHALLOW` 210, also for straightening its legs), any walkable ground
  only when that finds nothing; a search that finds no route is remembered (`path::FailedRoutes`,
  `GameMap::failed_routes`, saved: 8 slots, 16 turns, keyed by mobility and the two cells) and any search between
  the same two cells meanwhile fails at once. A route found serves the rest of a group (`path::FoundRoute`, the original's
  shared records): same goal cell, start cell the same or next to it, each ending at its own place; kept 16 turns on
  unchanged ground, 32 of them, and taken only when its first and last legs are clear for the newcomer [ours: the
  original shares any route still walked, unchecked]. Vehicles and the angel's look-ahead keep no cache.
- Half cells: a cell counts as walkable with one gentle quarter, but a step onto a steep quarter is refused. So a found
  route is checked where feet land (`path::footing_is_clear`), and when it crosses a steep quarter the way is searched
  again on half cells, the original's own grid (`path::searched_halves`; before, whole groups shuffled for good on a
  hillside of level 8). What joins what is known beforehand (`path::Regions`, half cells joined over gentle ground, and
  over any; worked out again when the ground changes), so a walker outside a building with no way fails without
  searching.
- The start cell may be impassable (ground raised into a cliff under her): she can step off it.
- A vault of knowledge's footprint is an ordinary rectangle, no pyramid-specific pathing.
- Stuck walkers: `Unit::stuck_watch` strands a walker or in-the-open attacker that makes no headway (the `Stranded` row); guards
  are left out on purpose (one settled on its orbit point legitimately stands still, and covering it starved a
  guard to death in testing).
- A direct move order (a player's or a script's, `Unit::note_ordered`) counts as arrived on an every-4th-turn check
  (`unit::ARRIVAL_CHECK`) once within 216 per axis of its point for a shaman, 440 for other people
  (`unit::arrived_near`, rev/spells.md "Walk-to-cast (person state 38) and move arrival"); it may so stop
  short. Internal walks (work, formations, guards, Armageddon's rally) go all the way to their point (ours: the
  original's own arrival for those is not traced).
- A shaman walking to cast on foot plans no route (`steer`, spells.md "Range").
- `path::nearest_reachable`: the cell a mobility reaches closest to a goal (walkers boarding a boat,
  vehicles sent where they cannot go, docs/specs/vehicles.md). It and `nearest_matching` step like the A*
  (`path::steps`: no diagonal past an impassable side cell), so the cell they find always has a route: two
  diagonally touching cliff cells stop both alike (before, the shaman walking to cast in the tutorial's Blast lesson
  picked a cell across a diagonal cliff line and stood stranded).

### Locked units
No order of the player reaches a unit (`GameMap::locked`, `shaman_locked`: unit orders, chained orders, the
shaman's own orders, spells and Teleport are ignored) while it is:
- flung (`Action::Tumbling`) or off the ground (`motion.height` set), `Unit::locked`: it is not hovered either, and
  it leaves the selection. Picking only takes a `PickableUnit`, which only `Unit::pickable` makes, None while
  locked: hover and selection (`selection::OnScreen::new`) cannot reach such a unit;
- listening to a sermon (`Action::Listening`,
  sermon.rs): the same "no order reaches it" lock (`selection::selectable` still excludes it like any other locked
  unit), but still an ordinary `PickableUnit` for hover/inspection, unlike `Tumbling`;
- inside a vault of knowledge, from the moment its full gauge sends her in until she is out by the door
  (done, worship.md), so nothing breaks its sequence;
- inside a prison (`GameMap::imprisoned`, worship.md "Prisons"), held there until the prison goes, then standing
  freed at its door (`Action::Freed`, `Unit::locked`) for 32 turns.

## Physics (done: `game_core::physics`)
A unit off the ground (`Motion::height` set) moves freely, every tick before its action (`Unit::tick`):
- `physics::step`: the position moves by the velocity (x, z in world units, wrapping), the height by its vertical
  speed, then gravity takes `GRAVITY` (32, the original's per turn) off the vertical speed; speeds are capped at
  `HORIZONTAL_SPEED_CAP` 192 and `VERTICAL_SPEED_CAP` 512 and slowed by `AIR_DRAG` 2 a turn (rev/people.md
  "Person physics": one tick is one original turn, so its per-turn numbers apply directly). All integers.
- Ordinary falls (the ground dropping under a standing or walking person: earthquake, erosion, flatten) use the same
  gravity, caps and drag, without fall damage; rising ground lifts people.
- At or below the ground under its new position (`Heightmap::height_at`), it lands: `height` None, velocity zero,
  a `Touchdown` with its vertical speed. Higher ground in its way stops it there too.
- Anyone thrown or blown along the ground bounces off a building's side (`physics::bounce`, rev/fire.md "Lightning,
  from cast to corpse"): stepped back 8 units at a time until out of its cells, its speed reversed on x if that
  crossed a cell column, else on z. No height test: a building is a wall however high they fly.
- A thrown unit (`Tumbling`) landing at `HARD_LANDING` (−200) or faster off the sea takes `FALL_DAMAGE`
  (`FALL_OUT_OF_WW_DAMAGE` 700, rev/people.md "Person physics"), shield or no shield, credited to its last
  attacker (`UnitEvent::HardLanding`, `GameMap::damage` with `DamageKind::Fall`); ordinary falls never hurt.
- A thrown unit that lands stays blown on the ground (`Unit::sliding`) with its horizontal speed, until it settles
  (rev/people.md "Blown on the ground: slope push and friction"). From the next turn, each turn
  (`physics::blown_ground_turn`): the slope push, 3/8 of the ground's drop across a cell along x and z (none across
  a valley crease, the slope 76 units either side pointing back in; ours reads the bilinear ground half a cell
  either side, the original the cell's triangle); friction only on a walkable spot (`physics::walkable`: the
  cell's corners within `WALK_ALT_DIFF2` 384, ours for the original's quarter triangle, a guess): `LAND_FRICTION`
  28 off each axis, `SHORE_FRICTION` 72 on a cell touching water (ours for the shore/sea shape classes); the caps;
  the move. It settles where it lands on a walkable spot slow enough (`vx² + vz² <= s² + s/4`, `s` its walking
  speed); too steep, it slides on down without friction. Its death with no health left, or its drowning, waits for
  that settle (the tutorial's blasted brave: landed in the sea, slid 113 and 47, dead 4 turns after the hit, as
  measured).
- Where it lands (`Unit::touch_down`, judged by its own mobility, so a boat's ground will be the sea), or settles
  after a slide:
  - in the sea: it drowns (`Drowning`, the same 16 turns as walking in, rev/people.md "Drowning"), once
    settled; or dies with no health left;
  - on ground it can stand on: Idle, or it dies if no health is left;
  - anywhere else (a cliff): thrown, it slides on down (above); only falling, it stands up, as in the original, whose ground
    height knows no cliff either.
  - on a building: nothing special, and nothing to port. The original's ground height (rev/people.md
    "Person physics") is a pure terrain-mesh interpolation of the cell's 4 corners, diagonal-split aware, with no
    building, unit or class check: a person landing on a footprint lands at ground level, inside the base.
- What throws it: `Unit::fling(push, ground)` adds the push to its velocity, lifts it off the ground and makes it
  tumble; its orders wait, as in "Interrupted, not forgotten", and it goes on with them once it has settled
  (rev/people.md "Knockback and landing" [exe]).
- In the air it is drawn spinning, 147 of 2048 a turn (`art::spun_dir`); sliding, it faces where it slides. Dust where
  it lands, on every landing (`units/dust.rs`, the teleport landing's puff [ours]).
- A tumbling unit on the ground and slow enough goes back to its order or Idle at once.
- Example: pushed up at 98 it rises 3 ticks to about 200 above where it left, and lands 8 ticks (0.67 s) later.

## Shaman on screen (client, `units/`)
- `SimClock` runs `GameMap::tick` at a fixed 12 Hz (`time::TICKS_PER_SECOND`, the original's turns); positions glide between the last two ticks (moves over a cell in one tick, teleport or reincarnation, are not glided).
- Each unit is a `Grounded` sprite quad (1 px = 1/88 cell: standing ~0.39 cell, half a site stone; feet at the
  anchor) turned to face the camera, drawn by `units::sprite_material` (`unit_sprite.wesl`): each kind's frames are
  one atlas of colour indices shared by all the tribes (`units::palette`: an index stands for a pixel's colours in
  every tribe, frames aligned on their feet, so the original's tribe layers and other shades come out exact), each
  tribe's colours in its rows of a colour table; a kind whose tribes don't have the same frames (the original
  shaman: an animation per tribe) gets an atlas per tribe. The shader rounds pixel art with Scale2x (EPX, on the
  indices) `POP3_SPRITE_UPSCALE` times larger (4 by default, 1 for plain texels) and filters linearly by hand (no
  blocky pixels), colours weighted by alpha so edges don't darken, with a health bar over the head (green -> yellow -> red) shown while the unit is alive and selected, or under the
  mouse for the player's own units (`hover::Hoverable::health`). With the options' Health bars on (`HealthBars`, kept
  in the settings; the original's display flag, commands 100/101, its key not traced), also over every damaged person
  of the player's, with either art, but one low on life (its sparkles instead) or a ghost (`units::bar_shown`,
  rev/spell-art.md "Status markers over people").
  Feet on the ground right under the unit (`Grounded` with no footprint), sprite and bar raised to its `motion.height`
  off the ground (terrain height units at the terrain's scale, glided between ticks, `drawn_lift`; the shadow stays
  on the ground). Sprite and bar are drawn pulled
  0.6 cell towards the camera along the eye-feet line and shrunk to match (`toward_eye`): same picture on
  screen, but slopes and bumps around the feet no longer cut the legs; real hills in front still hide her.
  The panel preview always shows the shaman's health.
- Markers over people (`units/markers.rs`, rev/spell-art.md "Status markers over people"), read from the unit's
  own state, nothing stored for them: shield rings (`statuses.shielded`, three rings one step apart rising and
  falling along the body, each person at its own phase from its id, tinted in the tribe's colour), bloodlust bubbles
  (`statuses.bloodlust`), the hypnosis halo (`statuses.hypnotized`), the low-health
  sparkles (`Health::is_low`: a quarter of the maximum or less); with the original files also the yellow arrow over the player's selected
  people, which then replaces the health bar (no bar at all). Without them: generated rings, bubbles, halo and stars, the
  health bar as above, no arrow. Frames step once per sim tick (the original's counter may
  be per rendered frame, unverified), raised 1.11 (sparkles, bubbles), 1.25 (halo), 1.0 (arrow) or 1/8 to 1 (rings)
  times the body frame's height. Shield and bloodlust run out (`status::Timed`: 180 steps of 8
  turns, about 120 s, a step on the turns where `STEP` fires at the unit's id, `Statuses::tick` in `GameMap::tick`
  before the units) and their markers blink in the last 15 steps (10 s): 2 turns on, 2 off, phased by the unit's id
  (as in the original). Own invisible and ghost people are drawn translucent, the invisible blinking faster and faster in their last 23 steps (`Timed::seen_through`; `units::ghost_material`: a cached
  alpha-blended clone of the unit's own kind+tribe+alpha-mode material at alpha 0.34, `pop3_format::ghost`'s 66%
  mix table decoded for the record but not replayed per pixel - docs/specs/sprites.md "Ghost"). `Statuses::ghost`
  is set by the Ghost Army spell (spells.md "Ghost Army", `game_core::ghost_army`), never expiring on its own. Another tribe's invisible
  people are not drawn at all, nor their shadow or markers, and cannot be hovered (`units::unseen`, rev/orders.md
  "Order validation: invisible enemies, wildmen, empty trees"). Not
  yet: the low-health sound. A ghost dying puffs up mist instead of the spirit-rise (spells.md
  "Ghost Army"). Sandbox Units has each
  follower kind with each marker, then all at once.
- Dust (`units/dust.rs`, cosmetic, simulation time: shown once the unit is drawn landed): when a unit stops landing, 10 soft generated motes spread 0.4 cell
  around its feet, rise 0.1, grow and fade over 0.8 s, facing the camera and pulled towards it like the sprites.
- Pose from the action: Idle, Walk, Pray (kneeling, original anim 93), Cast (jump), Drown (the original's panic run, the walk for the shaman and wildmen), Fall (dying, then lies still while dead), Chop, CarryWalk, CarryIdle (braves cutting and carrying wood: original anims 11, 9, 10; our units have their own; other kinds and the generated figures show idle / walk instead, `Pose::fallback`), Stranded (plain idle with the original's, `Pose::Unreachable` with ours; the arms-up `Pose::Stranded` is the original's winners' cheer).
  Timed actions (cast, dying) play once in step with the simulation, others loop.
- View direction: `facing * 45deg - camera yaw`, rounded to the 8 drawn directions (0 front, 2 screen right, 4 back).
- Art: with the original files, the shaman animations of `VSTART/VFRA/VELE` + `HSPR0-0.DAT` (see animations.md),
  per tribe; otherwise (or `--no-original`) our own shaman, `assets/units/shaman.png`, loaded by `units/sheets.rs`
  (unit-art.md "Our units"); `units/procedural.rs` can still draw a ~34 px pixel-art shaman in the tribe colour
  (feather headdress, staff) for every pose and direction (front / side / back, left ones mirrored). With the original files the other kinds
  use their original animations too (`art::Originals`, `original_anim`: tribesman body + outfit layer, the preacher too, see
  animations.md); otherwise they use our own sheets (unit-art.md "Our units"), else generated figures (`UnitSprites`, per kind and tribe), told apart by headgear, held item and clothes: brave
  (bare chest, hair tuft, empty hands), warrior (horned helmet, club), preacher (pointed hood, long robe, book), spy
  (dark cloak and cowl, dagger), firewarrior (red cone hat, flame in hand).
- Selection (`units/selection.rs`, player 0's living units): left click on a unit selects it, Ctrl+click adds or
  removes it; a left drag (over 6 px) draws a whitish box and selects the units whose middle is inside (Ctrl adds);
  right click clears. On the map the shaman is selected like any unit (click, Ctrl, box); clicking her panel
  preview selects her alone (and looks at her). Selecting a vehicle or building will not select the people inside.
  The cursor shows the selected count when more than one. Dead units leave the selection.
- Orders go to each selected unit as `Command::OrderUnit`: left click on the ground walks there
  (`grounded::pick_ground`), X stops. Units never pray anywhere: only at a totem or a vault of knowledge
  (`Order::Worship`, worship.md). C (cast selected spell) makes the player's shaman jump,
  Space looks at her.
- Dev: `SHAMAN=walk|cast|teleport|worship [SHOT_FRAME=n] just shot out.png` orders her at start to check a pose;
  `DROWN=n` sets `n` of the player's people (its shaman last) down in the sea nearest her.

## Reincarnation site (done: data + rendering)
- `game_core::site::ReincarnationSite { owner, x, z }`, stored in `GameMap::sites` (one per tribe, sorted by owner).
- Original levels: built at the tribe's shaman thing (person model 7). Tribes without a shaman get no site
  (some campaign AI tribes; levl2025 has none for the player).
- Generated maps: tribe 0 on low inland ground, tribe 1 on the land cell farthest away on the torus.
- Spawn ground: `flatten_for_spawn` levels the terrain to the site's own height (`ReincarnationSite::height`,
  captured once when the site is made; `MIN_SPAWN_HEIGHT` = 32 only a last-resort floor): height points within 3
  cells of the centre take it, a ring out to 4 cells is blended halfway. Integer-only, applied in owner order
  (deterministic). On real levels this happens inside the shaman's build ritual (settle, levelling, one shot per
  pillar), at load and on every reincarnation: buildings.md "Reincarnation site: the build ritual", which also has
  what differs from the original (its 5-cell disc growing over 21 turns, relocation to where she died).
- Not moved or removed by any `Command` (ours: the original relocates it, not done yet). `spawn_point()` is where
  the shaman appears at start and after death.
- Rendered as 8 pillars on the original's octagon of cells (`sites::SLOTS`: 3 cells out on the axes, (2, 2) on the
  diagonals, each on its cell's centre, turned to the centre, rev/worship.md "Reincarnation sites"); the
  camera starts on the player's (tribe 0) site.
  With the original files: the reincarnation stone (object 30) in the owner's tribe colour, textured from the
  level theme's `bl320` atlas (see objects.md), theme 0 on maps without one (sandboxes). Without them or with `--no-original`: our own
  (`totem_kit::site_stone`), a band and a mark in the tribe colour (no totem: the shaman stands at the centre). Stones face the centre (glyph side inward, as in the game).

## Standing on the ground (client)
Anything placed on the map (site stones, buildings, trees, units) is made of `grounded::Grounded`
parts: each part has its own cell position and footprint, and is set on the terrain exactly as the
mesh draws it (same triangle split, same `drop_at` curve), resting on its lowest footprint corner so
it never floats. Multi-part objects (a building's walls/corners) follow slopes instead of staying flat.
