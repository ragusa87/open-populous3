# Spells

`game_core::spell::Spell` -> `cast(&mut Heightmap) -> Option<DirtyRect>` (the terrain part). `GameMap::can_cast`
says whether a spell applies at its target; `GameMap::apply` ignores a cast that does not. Implemented:

| Spell | Effect |
|---|---|
| Land Bridge | aimed on the ground (`hud::spells::ground_spell`), within range, at land only (not open sea, `unit::is_sea`: the water on its way is raised); released like a blast 6 turns into her cast jump; starts at the caster's shaman as she stands when the command runs, or where it was aimed from on a god level (`GameMap::shaman_omni`: the ground under the bottom middle of the view). An effect (`land_bridge`, `EffectKind::LandBridge`): 4 height points wide (−1, 0, +1, +2 across the line), each moving every turn towards a straight slope between both ends' heights at cast (at least 90), `h += clamp(T − h, ±256) / (64 − turn)`, for 64 turns (`LAND_BRIDGE_MAX_CHANGE`, `LAND_BRIDGE_DURATION`): sea raised, hills in the way lowered. The editor's B brush is still the instant 1-wide line (min 32). While it builds, small opaque smoke sprites show on each of its height points, a new one every turn from the second to the end, 5 turns each (`sparkles::bridge_puffs`, rev/spell-effects.md "Land bridge smoke": hfx 314-321 with the original files, our own pixel puffs else; standing on the point [guess], gone with the effect; the other terrain effects but flatten get a tiny star there). Dev: `BRIDGE=x,z` (cells, from the player's shaman), `BRIDGE_TICKS=N` |
| Flatten | aimed on the ground at the exact point clicked (world units, `Spell::Flatten`), released 6 turns into the cast jump like a blast. An effect (`flatten`, `EffectKind::Flatten`), as the original (rev/spell-effects.md "Flatten (effect state 31)"): its level `T` is the ground height interpolated at the exact point, clamped to 0..1024; its 45 height points are those within √13 of the point's cell corner rounded down (`flatten::corner`, about 3.5 cells); each turn, those within a radius of the exact point (380 units on the first turn, growing by `spread / turns_left` of a 5120 spread: 380, 721, 1062, ...) move `h += (T − h) / (15 − turn)`, truncated, clamped to 0..1024, for 15 turns, so the middle levels first and the rim joins a few turns late with bigger steps, every point at `T` on the last turn: hills cut, hollows and sea filled. 32 sparkles on a ring 380 units inside the levelling edge, growing with it and going round 91/2048 of a turn a turn (rev/spell-effects.md "Flatten (effect state 31)"; ours: 64/2048 [guess]), each dropping smaller ones that fade in 4 turns (`sparkles::flatten_ring`; ours: the original's live 48, past the effect). Buildings on it follow the ground or collapse as on any moved ground (`foundation`, buildings.md "Foundation"). Free in the sandboxes. The editor's T brush is still the instant radius 4. Dev: `FLATTEN=x,z` (cast exactly on that height point, another tribe's), `FLATTEN_TICKS=N` |
| Erode | aimed on the ground (`hud::spells::ground_spell`), released like a blast. An effect (`erode`, `EffectKind::Erode`, `DURATION` 64 turns): `PASSES` (63) falloff-brush passes (the existing `Heightmap::raise` brush, radius 4), one per turn except the last (which only ends it), each centred `-4..+3` cells from the cast point on both axes (`map::Lcg`, two draws, `& 7 - 4`) — our own approximation of the original's per-cell steepest-descent slope pick (rev/spell-effects.md "Erosion passes"), confirmed sufficient rather than a new hydraulic simulation (docs/plans/spells.md "Erosion": "just a slower/deeper/longer-duration version of the falloff pattern already there"). Floored at sea level by `raise`'s own clamp, like every other terrain spell. Sparkles while passes remain, dropped once a cell is already at sea level (`sparkles`, `Effect::reshaping`). The editor's F brush is still the instant radius 4, -120 drop. Dev: `ERODE=x,z` (height point, another tribe's), `ERODE_TICKS=N` |
| Raise | editor brush, radius 3 +64 |
| Teleport | sandbox only (the original's hidden model 21 teleport moves the caster's own shaman, rev/spell-effects.md "Per spell"; see "Casting"): the caster's living shaman does her cast jump, then is at the target (`Unit::cast_teleport`); only onto ground she can walk (`Mobility::Walk`: no sea, no cliff), checked when cast and again when she lands (she stays if it no longer is); another order during the jump cancels it; she lands falling from a cell up (units.md "Landing") |
| Blast | aimed on the ground (`hud::spells::ground_spell`): the shaman's cast jump, and `CAST_RELEASE` (6 turns) into it, a fireball shot flies from her to the target (`FIREBALL_SPEED` 1000 world units a turn; "Casting" below). On arrival, a simple blast effect at the target (`blast::effect`, in `GameMap::effects`): the original's simple blast (rev/reference.md "Who is pushed, how often, and the launch"), 3 turns, each walking the cells around the blast's own cell ring by ring out to ring 2, 4 then 5 (`BlastConfig::rings`) in the original's ring-iterator order, clockwise from (0, +k) through +x, whose quirk walks each ring's first cell, straight along +z, twice, but the last ring's (`blast::ring_walk`; computed rather than read from MWSEARCH.DAT, the same cells in the same order, rev/spells.md "Blast push and flight"). Each living person outside buildings in a walked cell, but the caster's own shaman and angels, is pushed on each visit (`blast::push_from`): away from the blast point (toward -z on it exactly, never straight up) at 140 times `f` scaled by the ground's slope 32 units ahead (`blast::slope_factor`: about ×1.06 flat, up to ×2 where the ground falls away, floored at 3 climbing a rise) and up at 98 times `f`, `f = (1280 - d) / 1280` with `d` capped at 1280 (a push of nothing past it still throws). A hostile person is pushed every turn it is found and loses `BLAST_DAMAGE_PERSON` 50 each visit (`GameMap::damage`: not the shielded); a friendly one (own tribe, allied, wild) is never hurt and only pushed on the last turn, the first `BLAST_FRIEND_AFFECT` 5 visits of it (a doubled cell counting twice), in walk order. The pushes add to its velocity at once (`WorldEvent::Push`, `PushKind::Blast`); on each turn it is pushed the person moves two movement-and-gravity steps (`Unit::blast_pushed`, `physics::launch`: moved twice its velocity, measured), one otherwise, then tumbles and falls (units.md "Physics"): an enemy flies on between the blast's turns, pushed less (or not found) on the next one. So a friend on the centre gets 2 pushes on a 40° curve landing about 4 cells away, people 1.25 cells or more out of one push only slide. In the tutorial (`GameMap::tutorial`, level 79; rev/levels.md "Campaign progress and the tutorial flag") Blast's own blast is the short lethal one (`BlastConfig::TUTORIAL`): reach 512, rings 0..2 each turn, up 30, its hit life + 1 (all of a turn's pushes come before its damage, so the doubled-cell victim gets both pushes: a short hop, measured); whether Lightning's, a vehicle's or a whirlwind's simple blast reads the tutorial flag too is not traced (ours: no). Vehicles and buildings in the turn's last ring take their damage and wear as before. Every building the blast ever reaches takes `BLAST_DAMAGE_BLDG` 40 wear once (`WorldEvent::Wear`, the same accumulator hacking and firewarrior bolts feed, combat.md "Attacking a building"). Once the fireball lands, its own cast chain (rev/fire.md "Blast's own cast chain") also spawns two siblings alongside the blast (`blast::impact_events`): the burn cell (`ground_fire::burn_cell`, shared with Lightning's own strike: a tree, plant or wood piece there catches fire, `WorldEvent::BurnCell`; with nothing to burn, no fire) and a 9-turn explosion burst (`blast::explosion_effect`, `EffectKind::Explosion`, 7/0x26 "explosion 1" in the trace) - client-side, `blast_impact.rs`: a small flash (deliberately sized about a firewarrior bolt's own impact, not the blast's own multi-cell damage radius), drawn alongside the flying fireball's own small flickering flame (`blast_fireball.rs`). An angel of death is never pushed (`blast.rs`); a ghost it hurts is destroyed outright ("Ghost Army" below). A grey smoke puff rises there too (`firebolts::puffs` [client], the primitive every trail shares). Enemies in the blast's centre cell trail smoke for 16-31 turns, with embers while more than 8 are left (`BlastConfig::trails`, `WorldEvent::Trail`, `Unit::trail`), as do those of Lightning's and volcano fireballs' blasts, not of a vehicle's, a whirlwind's or the angel's. A blasted person does not "fight back" by any spell- or caster-specific rule (rev/combat.md "A blasted person fighting back", live-checked): once it lands it is idle with no order, and only the generic auto-attack scan (`look_every`, combat.md "Spotting") may later find an enemy near where it landed and attack whoever that is - ours already behaves so; the same should hold after any push or stun (Lightning, Swarm, Whirlwind), not separately checked. Dev: `BLAST=x,z` (cells, cast by another tribe), `BLAST_TICKS=N`; `BLASTS=x,z;x,z...` (fireballs of another tribe landing one after another, `BLAST_EVERY` ticks apart, 24 by default; `BLAST_CROWD=1`: the player's braves on disc 2 around each point and 3 of the caster's on it); the debug overlay draws each person's added-up pushes as an arrow (4 turns of the velocity, its height part standing up, a ring per push, its height part one turn of it), a faint line back to the blast point, for 3 s (`GameMap::blast_pushes`) |
| Lightning | aimed on the ground like a blast (`Spell::Lightning`, world units), released 6 turns into the cast jump, walked into range first; free in the sandboxes. An effect (`lightning`, `EffectKind::Lightning`, 8 turns: its flash's, a guess): on its first turn it strikes up to `LIGHTNING_NUM_KILLS` + 1 = 7 people in the open in the target cell, in id order (`WorldEvent::Strike`, `Unit::strike`; any tribe, the caster's own followers and enemy shamans too; spared: the caster's own shaman, angels of death and the shielded). Struck (rev/fire.md "Lightning, from cast to corpse"), they have no health left and the kill counts at once, but they fall dead only `STRUCK_TICKS` (17) turns later, wherever they are by then, in the air or the sea included (no drowning, no healing, no more harm): the strike's own simple blast throws them like anyone near. It sets a building covering the point on fire (aimed at a highlit building, the point is the building's middle, `Building::middle`, never its door: rev/spells.md "A hovered building") (`WorldEvent::SetFire`, `fire`: its survivors thrown out, one piece of wood lost), burns the trees of its cell or else lights a 24-turn ground fire (`ground_fire::burn_cell`, shared with Blast's own cast chain's burn cell, then `ground_fire::lightning`), and spawns a simple blast there. Drawn (`client lightning.rs`, rev/fire.md "Lightning, from cast to corpse", "The look" [exe]): sparks hanging behind the shot, one every 70 units, 7 turns each, on the line from where it set off (`SpellShot::from`, kept in `Strike::from`) to the bolt's start, not to the target; then the bolt, 3 turns, from 1024 over the ground straight above a person, or 3 cells short of a point on the ground towards the caster (`Strike::bolt`): 8 white strands, another zigzag each turn, straying 200 units aside at the top and less and less down to the target, with forks down from each strand's upper end, others each drawn frame; a flash where it starts, 8 turns. With an install sparks and flash are `hfx0-0.dat` 322-329 and 1361-1368, else a star and a glow of ours. Ours: the shot itself flies to the target (its sparks are only drawn towards the bolt), and the lines' widths and the forks' sizes, screen pixels in the original, are sprite pixels (`units::PIXEL`), smaller from afar. Victims show normally the first turn, carbonized the second (`Pose::Carbonized`, `Unit::struck_for`: anim 97, but a shaman walks and a wildman stands [exe]; CC0 art falls back to the ordinary fall), then tumble. Dev: `LIGHTNING=x,z` (cells, another tribe's), `LIGHTNING_TICKS=N` |
| Swamp | aimed on the ground like a blast (`Spell::Swamp`, world units), released 6 turns into the cast jump, walked into range first; a normal charge in the sandboxes (not free, unlike Teleport, Flatten and Lightning: `SpellBook::sandbox`). An effect (`swamp`, `EffectKind::Swamp`, 32 000 turns): no terrain change; every 4 turns (`swamp::KILL_EVERY`) it kills outright everyone standing on its 3 × 3 cells (`swamp::cells`), any tribe, even the caster's own, shielded or inside a building (`DamageKind::Swamp`: `effect::hurts` never gates it, unlike blast, lightning, swarm or hypnotise). Several swamps, any player's, can stand on the same cell: `GameMap::tend_swamps` sees every swamp at once and settles a contested cell on the most recently cast one there (`Registry`'s ids only grow, so the highest id is the newest); that one's own tally (`Swamp::processed`) grows, and once it reaches `SWAMP_NUM_PEOPLE` (10) it ends there and then, short of its full lifetime. The owner on each kill's `WorldEvent::Damage` is the claiming swamp's caster, for whatever later counts kills per player (score, mana: not implemented yet). Drawn (`client swamp.rs`, our own look, the original has no world sprite at all for it, only an aerial-map icon): a pale, misty patch a few centimetres over the ground, shaped by a handful of overlapping round lobes seeded from the effect's id (`blob_alpha`) so it reads as an irregular, cloud-like blob rather than the 3 × 3 grid it is built on, with a scatter of flat reed-like leaves lying on it (also seeded, `leaf_offset`/`leaf_yaw`). A tribe keeps at most `swamp::MAX_PER_TRIBE` (30): `GameMap::add_effect` removes its oldest when one more is cast (`swamp::over_cap`). It also ends on a sweep turn once `swamp::RUINED_CELLS` (5) of its 9 cells are open sea (`unit::is_sea`: shores are fine) or under lava at `swamp::HEATED_BLEND` (0x80) or more, whatever the slope (rev/spell-effects.md "Per spell" 11; `swamp::ruined`); checked before that turn's kills, so a ruined swamp kills no more (the order is a guess). Not yet: the player's own "remove my swamp" command, and an aerial-map icon ([todo](../todo/spells.md) "Swamp"). A swamp's kill, like the other ground-caused deaths (Earthquake's and Volcano's lava, Volcano's turn-110 burst), never goes through `effect::hurts`'s shield check: a shielded unit still drowns or burns when the ground under it changes (user-confirmed; the swamp's kill sweep never reads the shield flag), unlike a blast, lightning, swarm or hypnotise. Dev: `SWAMP=x,z` (cells, another tribe's), `SWAMP_TICKS=N` |
| Magical Shield | aimed on the ground like a blast (`hud::spells::ground_spell`), walked into range first, released `CAST_RELEASE` (6 turns) into the shaman's cast jump: at the cast point, not wherever the shaman herself ends up standing (confirmed). `SHIELD_NUM_PEOPLE` (6) nearest own followers in the 3 × 3 cells around the cast point (`nearest::in_block`) — not the shaman herself, not a wildman, not a Ghost Army copy (`UnitKind::FOLLOWERS`, `GameMap::cast_nearest_status`, the nearest-N selector shared with Bloodlust/Invisibility/Hypnotism, `nearest::nearest_n_fresh_first`) — are shielded (`status::Timed::steps(SHIELD_STEPS)`, 180 steps × 8 turns, 120 s). Whoever is already shielded, or hypnotised, is never picked: a recast goes to others and renews nothing (rev/spell-effects.md "What Magical Shield stops", the whole table of what it stops). Blocks Blast, Lightning and a firewarrior's bolt's damage, though the bolt still throws (`PushKind::Bolt`); does not block a swamp's kill, a landscape-caused one, an Angel of Death's nor Hypnotism (`effect::hurts`, `effect::pushes`). Ties at equal distance break on the lowest unit id (a guess, not traced, kept for lockstep replay safety). Drawn: the existing shield-ring marker (`units/markers.rs`), already wired to `Unit::statuses.shield`. |
| Bloodlust | aimed on the ground like Magical Shield (hidden spell, model 20): `BLOODLUST_NUM_PEOPLE` (6) nearest own followers in the 3 × 3 cells around the cast point are bloodlusted (`status::Timed::steps(BLOODLUST_STEPS)`, 180 steps, 120 s) `CAST_RELEASE` into the jump. Its damage math was already in place from the combat work (`combat::strength`'s ×3 attacker multiplier, `firebolt`'s ×3 bolt damage and its reload `>> BLOODLUST_SW_BLAST_X`, all reading `Unit::statuses.bloodlust` directly) — what was still missing, now added to `GameMap::damage`: a bloodlusted *defender* takes `>> BLOODLUST_HEALTH_SHIFT` (÷8) of an incoming blow or bolt, independently of the attacker's own multiplier; a blast, lightning bolt or swamp kill is untouched (bloodlust only softens a fight, not a spell). No early-end condition, unlike Invisibility: it just runs out. Drawn: the existing red-bubbles marker (`units/markers.rs`), already wired to `Unit::statuses.bloodlust`. Which levels grant it is not known: header bit 20 only appears among levels 1 and 2's leftover bits, which `known_in_header` ignores, so only a discovery thing gives it today. Its original panel icon is not found (none in `hfx0-0.dat` 1057-1074; Magical Shield's neither): the name stands in. |
| Invisibility | aimed on the ground like Magical Shield: `INVIS_NUM_PEOPLE` (6) nearest own followers in the 3 × 3 cells around the cast point turn invisible (`status::Timed::steps(INVIS_STEPS)`, 180 steps, 120 s) `CAST_RELEASE` into the jump. Enemy auto-targeting skips an invisible unit entirely (`spotting::first_seen`'s target filter); the player cannot hover one, so no attack order is ever given on it, but an attack ordered while it was visible keeps going (rev/orders.md "Order validation: invisible enemies, wildmen, empty trees": its path has no invisibility test). Ends early (`Unit::show_itself`, rev/spell-art.md "Poses, invisibility, cursors and spell art" [exe]) on entering a melee, for both fighters (not in a challenge, nor on the way to it), on an attack order on a building, and as a spy sets fire, a preacher strikes a listener (the preacher's own, on each strike: rev/preach.md) or a firewarrior throws. Drawn: the player's own invisible people translucent, another tribe's not at all (units.md "Status markers"). |
| Convert | aimed on the ground (`hud::spells::ground_spell`), released like a blast; free charge count from the demo loadout, a normal charge otherwise. An effect (`convert`, `EffectKind::Convert`) at the cast point, as the original (rev/spell-effects.md "Convert wild"): it lives 18 turns (22 for a computer caster, `Tribes::is_computer`), back to 18 at each conversion, so it keeps going while there is someone to convert. A try 2 turns after the cast, then every 8, while the caster's tribe has room (`headcount::MAX_POPULATION`): of the living wildmen in the 5 × 5 whole cells around the cast cell (7 × 7 for a computer caster), the nearest to the cast point on an all-land cell becomes a brave of the caster (`WorldEvent::ChangeOwner`); those on a coast or sea cell are not converted but walk just inside the nearest land cell and wait there 64 turns without wandering (`WorldEvent::StepInland`; ours: a 2-cell search, the original turns away from the coast and walks until on land). A caster's tribe that "gives up and sulks" ends it at its first try with someone to convert, nobody converted. `Unit::change_owner` keeps a kind for an ordinary conversion (a warrior stays a warrior) but turns a wildman into a brave; the brave keeps the wildman's id (the original makes a new person) with the conversion flash on it for 8 turns, as for a preacher's convert and the site levelling's (`convert_flash.rs`). The ring (`convert_ring.rs`): 4 gold sparkles a turn at random angles on a circle of 2.5 cells around the cast cell's centre, each 4-7 turns, the levelling's star sprite; the cast sound once. Dev: `CONVERT=x,z` (cells, the player's cast, with a wildman placed next to it), `CONVERT_TICKS=N`; the dev overlay draws its square |
| Hypnotism | aimed on the ground like a blast (`hud::spells::ground_spell`, not self-cast). An effect (`hypnotism`, `EffectKind::Hypnotism`, one turn: the whole spell happens at once, nothing lingers): the `HYPNO_NUM_PEOPLE` (6) nearest people of other tribes around the cast point — not a wildman, not a shaman; a shielded one too, who loses the shield (rev/spell-effects.md "What Magical Shield stops") — join the caster's tribe for `HYPNO_STEPS` (55) steps × 8 turns (440 turns, 36.7 s): `WorldEvent::Hypnotize`/`GameMap::hypnotize`, which calls `Unit::change_owner_keeping_body` (like an ordinary conversion it resets orders and other statuses, but — confirmed live, 0x50EB00, unlike an ordinary conversion — keeps the captured person's current life and carried wood, both across the capture and across the later revert) and then records `status::Statuses.hypnotized`/`hypnotized_from` on top. A not-yet-hypnotised person sorts before an already-hypnotised one regardless of distance (`nearest::nearest_n_fresh_first`, the selector shared with Magical Shield/Bloodlust/Invisibility, the last two with the same recast-priority rule): a cast reaches fresh captives first, recapturing an already-hypnotised one (even the caster's own enemy's catch) only to fill what room is left. Recapturing changes who currently controls the unit and restarts its timer, but `hypnotized_from` always keeps the tribe from *before its very first capture* — chasing through as many recaptures by different tribes as happen in between, never overwritten with an intermediate captor. Once the timer runs out (`GameMap::revert_expired_hypnosis`, checked every tick right after `Statuses::tick`), it reverts to that one true original tribe — unless that tribe is wiped out by then (`GameMap::tribe_wiped_out`, the same check the win/lose Outcome model uses), in which case the change stays permanent (confirmed: "if their tribe is gone, they stay"); `hypnotized_from` is cleared either way, so this never fires twice for the same capture. Drawn: the existing hypnosis halo marker (`units/markers.rs`), already wired to `Unit::statuses.hypnotized`. Dev: `HYPNOTISM=x,z` (cells, the player's cast, with an enemy placed next to it), `HYPNOTISM_TICKS=N` |
| Volcano | aimed on the ground like a blast (`hud::spells::ground_spell`); 1 charge. A multi-phase controller effect (`volcano`, `EffectKind::Volcano`, `TOTAL_TURNS` 160 turns): `RUMBLE_TURNS` (80) of nothing but rumbling — drawn client-side as Ground Shake (`ground_shake.rs` [client], `effect::GroundShake`), a camera shake (a kick and a roll on the camera itself, not a trembling terrain mesh) within `SHAKE_RADIUS_CELLS` (6) building towards the rise; its magnitude and reach are our own guess, untraced, shared with Earthquake's own shake the same way `lava` is shared by their aftermaths — then `RISE_TURNS` (59) of the cone rising one `TerrainChange::Volcano` turn at a time (`volcano::apply`/`step`, the usual "ease towards the target, land on it the last turn" shape) — within `RIM_RADIUS_CELLS` (2.5) a real depression (not the trace's "plug": a crater, not a raised feature), down to `CRATER_FLOOR` (0, a guess: no number given, mirroring the rim's own absolute extreme) at the very centre, rising to the engine's own ceiling `MAX_HEIGHT` (1024) right at the rim, then sloping back down to the ground's own height at cast by `SLOPE_RADIUS_CELLS` (5). At `DESTROY_AT` (110, 30 turns into the rise), the `DESTROY_AREA_CELLS` square glows first (`Volcano::pre_glow`, drawn client-side by `lava.rs` [client]'s `VolcanoGlowView` reusing `LavaView`'s own molten look at partial, ramping strength — a guess, untraced: the trace gives no cue for the burst below, otherwise invisible until the crater finishes rising): every building in that area is destroyed outright (`WorldEvent::Destroy` → `GameMap::burn_down`, bypassing the normal wood/wear-down model) and everyone there, open or inside, catches fire (`WorldEvent::Ignite`/`Unit::catch_fire`, confirmed: never an outright kill) but the caster's own shaman (`effect::hurts`'s `DamageKind::Lava` eligibility rule, shared with `lava` itself). Once shaping ends (`SHAPING_TURNS` 139): a `lava::flowing` effect is spawned over the crater's own cells (rev/fire.md "Volcano lava flow", confirmed in detail: a downhill-following spread, not a disc interpolated between two radii) — seeded over `INITIAL_RADIUS_CELLS` (1.5), each mature cell (`MATURE_BLEND`) either pushes into its downhill neighbour (the lowest of its 8, the first in compass order on a tie) or, flat, deepens itself; an accumulator stops growth at `GROWTH_TURNS` (192, 16.0 s) or sooner once it passes a cap, then `FADE_TURNS` (16, 1.3 s) of fading, then the whole footprint becomes a permanent ash scorch (`WorldEvent::Scorch`, `GameMap::ashes`, the same 6000-turn hold as a destroyed building's own). The original keeps each cell's direction from the last height edit there; `lava::downhill` reads the live ground, the same thing if an edit refreshes its neighbours too [guess]. Every cell still hot (`IGNITE_BLEND`) sets alight whoever and whatever stands on it, every turn (`Unit::catch_fire`, units.md "Interrupted, not forgotten") — never an outright kill (confirmed, the same correction as the turn-110 destruction above). Each cell's own drawn alpha fades with its own blend (`LavaView`'s own `blend_alpha`, client-side only) rather than popping to full strength the instant it's seeded or off the instant it's removed, so a growing or cooling edge reads as a gradient, not a hard cutoff; a cell an actual spread step just added additionally flashes a brief directional "pour-in" highlight (`CellArrival`/`pour_in_alpha`, client-side only) sweeping from the corner facing the neighbour it spread from, before settling into that same fade — without it, cells only ever lit up in place, one tile after another, instead of reading as a single flow pouring downhill from tile to tile. On each of cast turns `FIREBALL_START`-`FIREBALL_END` (115-150; distinct from the rocks' own 105-130, starting while the cone still rises) it throws fireballs (`Volcano::throw`, rev/fire.md "Volcano fireballs") from a point 0-254 units from the centre, at the ground's height when cast: 1 turn in 4 a burst of 0-7 small ones, 1 in 4 a big one 100 higher, else none - about 31 small and 9 big in all. Each (`volcano_fireball::VolcanoFireball`, `GameMap::volcano_fireballs`) flies from its own random kick (96-223 a turn out, 256-383 up, 32 a turn of gravity, no drag) until it meets the ground, 3-10 cells out on the flat, and lands on land and sea alike: a simple blast that panics no one, a burst, and whatever stands on the cell burns (no fire of its own on bare ground). Small and big differ only in looks (`volcano_fireball.rs` [client]; the small ones trail grey smoke, the big ones cream, `firebolts::puffs`). The lava and the fireballs outlive the controller. A fireball's own damage is `DamageKind::Blast` (a shield blocks it, same as a plain blast); lava's own ignite is never blocked by a shield (like Swamp). Sparkles while it's still rising (`Effect::reshaping`, same convention as Land Bridge/Flatten). The 26 decorative rocks (rev/fire.md "Volcano rocks") are drawn client-side only, no `EffectKind` data of their own (`client volcano_rocks.rs`, `views::WorldView`): one born each of turns 105-130 at a random angle and landing distance 1536-2558 units (3-5 cells) from the centre — the trace's own placement numbers. Drawn as a camera-facing sprite like wood (`wood.rs`): the original's rolling rock (`hfx0-0.dat`, `VOLCANO_ROCK_SPRITES`, frames 346-349 picked by position, `346 + ((x >> 6) + (z >> 6)) & 3`) when the original files are allowed, else our own small procedurally generated stand-in (4 seeded grey-brown blobs, no original art to trace). Motion is our own invented stand-in, not the original's (which has no launch at all — "no initial velocity", created already at rest on the slope at its landing point): ours instead visibly ejects each rock from the crater's own centre, arcing out to that landing point under gravity (`FLIGHT_SECS`, a `peak × 4t(1−t)` parabola scaled by throw distance, the same shape `units::mod.rs`'s boarding hops use), then rolls downhill from there (`downhill_at`, a finite difference on the real terrain under its landing point, same spirit as the trace's own "slides while the slope is above 24" without its exact per-triangle physics — steeper ground rolls it farther, flat ground barely at all, with a friction-like ease-out) before settling and fading after `REST_SECS` ("about 10.7 s", the trace's own rest-before-deletion timer). `Grounded` re-samples the real terrain height under it throughout, so it genuinely falls and rolls over the land's own shape. No damage, no collision, nothing for the simulation itself to do. Dev: `VOLCANO=x,z` (cells, the player's cast), `VOLCANO_TICKS=N` |
| Firestorm | aimed on the ground like a blast; a pure scheduler effect (`firestorm`, `EffectKind::Firestorm`, `DURATION_TURNS` 220 turns, 18.3 s, file-confirmed): every `FIREBALL_EVERY` (4) turns, one `panicking_blast` fireball lands at a random point of the 6 × 6-cell area around the target (`volcano::random_point_in_area`, the shared helper, same shape as Volcano's own second half) — "about 55" fireballs over its lifetime (220 / 4 exactly). Each impact, beyond the fireball's own simple-blast-that-panics (radius 5 cells, confirmed — rev/fire.md "Fireball impact"): on land, a `ground_fire` effect at the landing point (confirmed this session: the original creates the exact same scenery object Lightning's own strike does, not Lightning's tree-burns-else-fire branch) and, if a building covers the point, it catches fire (`WorldEvent::SetFire`, same call as Lightning's). One landing in the sea only splashes (`PanickingBlast::wet`: no blast, no fire; the splash as its ball gets there, sounds 0x55 and 0x2C). Every fireball and its fire outlive the controller once it ends (`panicking_blast::VISUAL_TICKS` past its own 3-turn blast, purely so its fireball-shot view below has room to play out). Drawn: the landing flame (`ground_fire.rs` [client]) as before, plus each fireball's own flight (`fireball_shot.rs` [client], `views::WorldView` of `panicking_blast`'s effect): a bright ball falling from above, shrinking as it nears the ground (rev/fire.md "Firestorm fireballs": the original's own sprite, hfx 1120-1127, shrinks the same way), a few dimmer embers trailing behind it (not `smoke.rs`'s grey puffs), landing in a flash that grows and fades into a last puff of smoke (hfx ~1180-1210, approximate bounds) — our own invented flight and timing throughout, not the original's own speed/fall-distance numbers. Dev: `FIRESTORM=x,z` (cells, another tribe's), `FIRESTORM_TICKS=N` |
| Earthquake | aimed on the ground like a blast; a timed controller effect (`earthquake`, `EffectKind::Earthquake`, `DURATION_TURNS` 120 turns, 10 s, file-confirmed) of shake — drawn client-side as Ground Shake (`ground_shake.rs` [client], `effect::GroundShake`, shared with Volcano's own pre-eruption rumble), a camera shake (a kick and a roll on the camera itself, not a trembling terrain mesh), a quick ramp up, a steady tremor within `SINK_RADIUS_CELLS` (8), a quick ramp down; its magnitude is our own guess, untraced. One of 4 ways is rolled on its first turn (`rand & 3`; the original's when the effect is created, rev/fire.md "Earthquake lava flows": nothing about the terrain or the caster). At `SINK_AT` (60, confirmed) turns in, once: the half of the ground within `SINK_RADIUS_CELLS` (8) that way picks (`earthquake::in_sunk_half`: 0 z < 0, 1 x >= 0, 2 z >= 0, 3 x < 0, in height points from the cast cell) sinks by up to `SINK_AMOUNT` (600) — the `raise` brush on that half (`TerrainChange::Sink`, `by: -600`) rather than the trace's own distinct `600 × (4096 − d) / 4096` falloff, an approximation like Erode's own reuse of the same brush — and a lava fissure opens along the half-disc's straight edge, centred on the cast cell (`lava::effect`, the "lava square" patch this module was named for, rev/fire.md "Volcano lava flow": several short-lived single cells approximated as one patch with a shared blend clock), a strip of `FISSURE_CELLS` (2 x 10) cells, -5..4 along and -1..0 across, its open sea cells left out; each end of its long edge at across 0 (ways 0, 1) or -1 (ways 2, 3), if all land, starts a lava flow 1 time in 2, growing `EARTHQUAKE_GROWTH_TURNS` (24) turns then fading like a volcano's (rev/fire.md "Earthquake lava flows"); the fissure decays and self-destructs on its own (confirmed: `MATURE_BLEND` 196 down `STATIC_DECAY` 2 a turn, gone below `GONE_BLEND` 127), no lifetime of our own to guess, scorching its cells into the same permanent ash a destroyed building leaves (`WorldEvent::Scorch`, `GameMap::ashes`) once they're gone, same as Volcano's own flow. The three building-shake checks at turns 24, 56 and 88 are done (`earthquake::Earthquake::shake`, `WorldEvent::Shake`, confirmed 20/128 chance per building within `SHAKE_HALF_WIDTH_CELLS` (8, "16 × 16 cells") of the cast point): a hit costs the building one piece of wood outright (not the ordinary wear-threshold model "Attacking a building" uses — the same direct-loss primitive fire's own burn tick already has), its occupants out if its build stage was 3 or more (`Building::throws_out`, `GameMap::throw_out`), and only if that was its last piece, a partial explosion (`GameMap::burn_down`) — confirmed from the trace's own function-level row that the explosion is conditional on the wood running out, not unconditional on every hit. Dev: `EARTHQUAKE=x,z` (cells, another tribe's), `EARTHQUAKE_TICKS=N` |
| Angel of Death | aimed on the ground like a blast; model 13, `AOD` (rev/angel-of-death.md "Angel of Death mechanics", rev/spell-effects.md "Per spell" row 13). Cast: a controller effect (`angel_of_death::Cast`, `EffectKind::AngelOfDeath`, invisible throughout) for an invisible meteor falling from height 2048 for `FALL_TICKS` (8 turns); on its last turn a real terrain ripple (`Shockwave`, `EffectKind::AngelOfDeathShockwave`, `apply_shockwave`: an outward-travelling ring, 9 turns, amplitude 64 down to 0 in steps of 8 — a genuine rise-then-settle, not a sprite); the turn after, the real creature appears (`WorldEvent::SpawnAngelOfDeath`, `UnitKind::AngelOfDeath`, `Unit::angel`), 100 over the ground, and rises 8 a turn for `APPEAR_TURNS` (36), its body growing from nothing over the first 24. It then shows itself to the player (`Phase::Show`, `Face`, `Leave`; rev/angel-of-death.md "Angel of Death flight pose, wing beat and dive", "Scripted approach" [exe]): it flies up to height 2200 (`SHOW_HEIGHT` [ours]: at the original's 2816 it is just over the top of our view) at 6656 from the point they look at, on the camera's side, so close up and about level with its eye, faces the camera 32 turns tipped at -45° and roaring on turns 14 to 22, then turns away for 32 turns down to 768; it gives up at once when that place is over 12288 away or the camera moves, and after 120 turns. The client tells where the player looks (`Command::Look`, `GameMap::viewpoint`) only while an angel needs it; with nothing told, in a multiplayer game [guess] and for a statue's angel it goes straight to the hunt. Guesses: its climb (`SHOW_CLIMB` 48) and how much counts as a camera that moves (`Viewpoint::moved_from`). Then it hunts. From there it runs entirely on its own (`GameMap::tend_angels_of_death`), never through `Command` (`Action::can_take_orders`'s own exclusion list keeps it, and whoever it grabs, out of reach). It hunts a rival angel first, else the nearest eligible enemy anywhere on the map (shamans included; not someone already grabbed, thrown through the air, or being preached to); waits `ENGAGE_WAIT` (2 turns) on a plain victim, then frightens the enemy people in the open on the 3 x 3 cells round it, once (`angel_panic`: away from the angel, up to 455/2048 aside; no shaman nor angel), and flies to it at `CLOSING_SPEED` 160 (200 for one at a tower's post, one still on a door cell or a rival), its speed going up ×38/32 a turn (at least 4) and down ×30/32 (`accelerate`), turning 112/2048 a turn (56 otherwise; `[ours]`: slowing right down when far off course after a rival), and swoops down onto it: from the standoff on, its height moves toward the victim's own (the ground under it, or its height in the air) at a vertical speed timed to arrive with it, |dh| / max(1, distance / speed), halved within twice that speed and again within once (`dive_step`, rev/angel-of-death.md "Angel of Death flight pose, wing beat and dive"; plus the victim's standing height on its building, `standing_offset`: 70 at a boat hut, 116 at an airship hut, a drum tower's platform `TOWER_PLATFORM` 250 `[ours]`, 0 elsewhere), rising 64 a turn when under 100 over the bare ground while closing in or carrying (`MIN_CLEARANCE`, `FLOOR_RISE`), and 100 over the top of a building or tree under it the rest of the time (`BUILDING_TOP` 400, `TREE_TOP` 300 over the ground, `[ours]`: the simulation keeps no object heights). A whirlwind over its cell spins it on the spot for `SPIN_TURNS` (16) turns, its hunt dropped (once round [guess]; a carry goes on [ours]). Otherwise it roams at `SPEED` 160 and eases 16 a turn to 600 to 631 over the ground, rolled again every 8 to 23 turns. It grabs once both |dx| and |dz| are under `GRAB_REACH` 504: a unit in a drum tower at its post, one in any other building at the building's centre `[ours]`, the building taking one step of wear; a vehicle passenger is taken off and its vehicle jolted `GRAB_VEHICLE_PUSH` (40) along the angel's heading (rev/angel-of-death.md "Vehicle passengers"; the original's push is slope-scaled, ours not). It then carries the victim `CARRY_TICKS` (28 turns) at 30/32 of its speed, slowing to half that, climbing to 800 over where it grabbed at `CARRY_CLIMB_RATE` 48 a turn (rev/angel-of-death.md "Carry turn"): with the 5 cells ahead free of buildings and vehicles (`way_clear`; the original's per-cell bitmap check is skipped) it curves 22 a turn to the side its victim's id parity picks whenever the way along the new heading is clear too, banked 170; blocked at the grab, it slows to a standstill, level, until it turns about; at countdown 8 it takes the victim's life (half of it under Bloodlust), counts the kill (a ghost is not counted) and throws it (`throw_velocity`: 400 added to its velocity along the angel's facing, its vertical speed 138, from 46 under the angel, never under the ground; the blown-person physics then clips it to 192 a turn on each axis, gravity 32, drag 2) — the victim tumbles, dead once it lands, a bloodlusted one on fire then — and at countdown 7 it stops, kicks back 256 and turns about, back to hunting once the carry ends. Its end: once it has lived `AOD_DURATION` (2500 turns) or made `AOD_KILL_COUNT` (40) kills (`balance::Angels`, read from `constant.dat`, `LIFE_AOD` too), and never while closing in or carrying, it leaves over 16 turns (`Phase::Retire`: towards 500 over the ground, 12 a turn) and is removed; at 2 life or less it goes at once in a simple blast (`end_angels`; also when its tribe is wiped out). A victim still held falls and is on fire once down. Against a rival angel it hits once within 312 on both axes: each loses the other's whole current life, so the weaker (both when equal) goes in its blast, the rival is pushed 800 along the angel's heading and 138 up, and the hit counts as a kill. People inside buildings and aboard vehicles are never frightened (the original panics passengers but leaves them seated, its one effect, a panicked driver setting its vehicle off, not done); never pushed by a Blast, excluded from Swarm's own sting. A firewarrior may shoot it (`attack::may_shoot`, never a melee or a challenge), only a bolt aimed at it reaching it, for 25/256 of `TARGET_DAMAGE` (`SW_BLAST_DAMAGE_AOD`), never thrown. Left undone ([todo](../todo/spells.md) "Angel of Death"): its roar, its shadow growing and the smoke as it appears, the shadow shattering as it goes, and spawning one from a totem gift or trigger type 5 (only the spell, the dev var and the statue gift make one). The statue gift (level 5's winged-death totem, effect 91: `statue_angel.rs`, `GameMap::statue_angels`, rev/angel-of-death.md "The statue angel and its squadron (effect 91)" [exe]): released for the praying tribe (never in a multiplayer game), it claims the winged death head on its cell and holds a fresh angel 600 over it facing away from the totem's front, swaying by an amplitude growing 3 every other turn from 5 to at most 170 while the totem breaks up (`SHATTER_TURNS` 99, then `Totem::removed`; drawn as its polygons leaving one after the other in any order [ours: not its twin's 3 stages of faces], `explosion.rs` `statues_break_up`), then after a turn's pause rocking 22 either way while it rises out of it for 24 turns (64 at once, then 8, then 4 a turn), its wings still on one key frame of the glide until they first beat (`Wings::hold`); a fresh one appears if it is killed meanwhile; with no head on the cell, a lone angel goes straight to its cruise. The angel's prologue (`angel_of_death::Phase`: no hunting and no panic meanwhile, in place [guess]): an 18-turn cruise, then an 80-turn squadron launch (`launch_step`): 2 wingmen at turn 16 copied from it (time left, kills and life), sliding 116 a turn a quarter turn to either side for 8 turns, 2 more at turn 48 copied from those, sliding the same; at turn 72 the wingmen are let go, each hunting `slot × 16` turns later on a random heading, and at turn 80 the leader turns a quarter and hunts. Five ordinary angels of the praying tribe from then on. Drawn (`angel_of_death.rs` [client], `views::WorldView`; rev/angel-of-death.md "Angel of Death flight pose, wing beat and dive"): the real creature as the original's own 3D object-bank mesh (like a vehicle, not a 2D unit sprite), one textured mesh at a time: `WINGED_DEATH_BEATING` (100) from the moment it commits to a grab (closing in, past the standoff) until it lets go, `WINGED_DEATH_GLIDING` (107) otherwise, starting gliding. Its points are replaced every drawn frame by its morph record's 12-frame loop (`pop3_format::morph`, `morph0-0.dat`: key frames 101-106 or 108-113 and the half-way points between them). A pose change walks a 0..5 counter one step a turn, the points snapping from the last loop frame through transition frames 114, 115, 115, 116, 116 (the other way round toward gliding), each landing in 2 frames, then the new pose's loop starts at frame 0; a reversed request walks back (`Wings`). The loop and the turns run at 12 a second of game time (`[ours]`: the original steps the loop once a drawn frame, its draw rate not measured). Turned by its heading, tilted by the simulation's own pitch and bank (`Flight::pitch`/`bank`, each moved a constant rate a turn, `step_angle`: nose up with its speed deficit at 45, back to level at 1 — so a pitch taken while slow lasts through the dive and carry — and leaning into turns sharper than 90° at 56, its rate back to level `[ours]`), lifted to its flight height and glided between ticks (`[ours]`: whether the original interpolates is not traced). The climb-out freeze on key frame 112 is not drawn yet: in the original only the statue angel enters it (`Phase::Rising` and before). With `--no-original`, our own (`angel_kit.rs`): a hooded figure with a bone mask, its robe in the tribe's colour, on two feathered wings flapping with the same loop while beating, swept back while gliding. It puffs smoke out of its mouth each turn it roars, 2 puffs a turn within 640 units as it appears (`angel_of_death::puffs_out`). Its ground shadow needed no new code (`units/shadow.rs` already casts one for every unit, any kind); a unit it has grabbed is drawn hanging from its captor's mouth as drawn (`angel_of_death::Mouth`: the frontmost point of the posed body on its centre line, moved with its glided height, heading and tilt; its feet `HOLD_DROP` 46 under it, never under the ground [exe]), else at its glided flight height (`units::SimClock::held_lift`), not dragged along the ground, since the simulation only copies its `x`/`z` to the angel's, never its height. The meteor carries a rigid globe of 42 glowing sparks down (`angel_meteor.rs` [client], rev/angel-of-death.md "Opening cast: the spark globe" [exe]): 6 rings of latitude (elevation 170k - 512 of 2048, k 1-6) of 7 sparks 341/2048 apart, radius 512 flattened to 256 in height, centred on the meteor falling 256 a turn from 2048 and turning 64/2048 a turn; the turn after it lands each spark flies off on its own seeded heading at 96-223 a turn, kicked 256-383 up with 32 a turn of gravity, and goes once under the ground after a turn of flight. The sparks are their own entities timed from the cast's start tick, since they outlive the 9-turn cast effect; our own glowing dot, not the original's animated sprite. The ground shockwave needed no client code of its own: a real terrain change, redrawn by the terrain mesh like any other. The blast it goes in stays invisible, like Lightning's and a building's own destruction (a push/damage effect, not a decal). Dev: `AOD=x,z` (cells, another tribe's), `AOD_TICKS=N` (with `GAME_SPEED=0`: the fall and its sparks, the ripple, then the creature). |
| Swarm | aimed on the ground like a blast (`Spell::Swarm`, world units). An effect (`swarm`, `EffectKind::Swarm`, `DURATION` 200 turns, 16.7 s): the cloud itself has no terrain change and no drawable body of its own (same convention as Swamp) and wanders within `LEASH_CELLS` (6) of the cast point — steering back once further out, otherwise a fresh random heading every 1-32 turns (`REAIM_TURNS`) — at `SPEED` 80 world units/turn (`crate::angle`). Every `STING_EVERY` (8) turns: every living, open, non-shaman enemy in the 3 × 3 cells around its *current* position (`swamp::cells`, reused) takes `PERSON_DAMAGE` 100 (`DamageKind::Swarm`: no friendly fire, no shaman of *any* tribe — broader than Lightning/Lava's "only the caster's own shaman" rule — and still blocked by Magical Shield, unlike Swamp) and panics unless shielded; an enemy vehicle with passengers in that same area gets `WorldEvent::PutOut` — `GameMap::unload` onto nearby land if close enough to shore, else `GameMap::put_out` where it is (falls from a balloon, drowns off a boat at sea). Up to `MAX_RAIDS` (3) times, every `RAID_EVERY` (64) turns, it raids one enemy building with occupants in reach: `WorldEvent::Raid` throws its people out and panics them (`GameMap::throw_out`, the same primitive fire's own burn-tick uses) and each took the same sting damage. Drawn (`client swarm.rs`, our own look — the original draws up to 60 separately-spawned point-sprites scattered near the invisible cloud, re-centring on its current victim, rev/spell-effects.md "Insect plague"; `[ours]` simplification: `BEE_COUNT` (24) camera-facing dots trickling in over the effect's first turns rather than 60 individually-timed ones): a soft round dot each, black (the exact original byte was never decoded, `[ours]`) except `TRIBE_CHANCE` (25%, bumped well past the trace's own "roughly one in sixteen" — near-invisible at the size a dot actually renders at — `[ours]`) tinted the caster's own tribe colour instead (`sites::tribe_color`), each looping its own oval around the swarm's live position rather than a uniform circle (`buzz`: a random long-axis heading per bee, reads as a loose flock banking around the cloud rather than one spiral), hovering `HOVER_HEIGHT` above the ground with a small bob on top. Every bee of every swarm shares one of a handful of pre-built materials (`tribe_material`/`SwarmAssets`, one per tribe plus the neutral tint, built once at `Startup`) rather than a fresh `StandardMaterial` per bee, so same mesh + same material batches on the GPU. Dev: cast through the HUD (`SpellKind::Swarm`), or `SWARM=x,z` (cells, another tribe's), `SWARM_TICKS=N`. |
| Ghost Army | aimed at a point like Blast (`Spell::GhostArmy`, model 9, `GARMY`; cost 18 000, 4 charges, 60 s
cooldown, range 4096/8 cells). A one-shot controller (`ghost_army::Cast`, `EffectKind::GhostArmy`, `CAST_TICKS` 5
turns, 0.4 s, exe-confirmed): the first 4 turns are no-ops (its mist burst is drawn
by the client, 20 puffs over 1.5 cells round the point, `units::dust::ghost_puffs`; the cast's sound, `SoundCue::GhostArmyCast`, plays), the
last does the real work. It scans the caster's own living units in the cast point's 3 × 3 cells (`nearest::in_block`) — an
existing ghost counts as a candidate too, traced, "nothing excludes it" — and copies whichever present kind has the
lowest `KindStats::ghost_cast` priority (shaman > firewarrior/preacher/spy/warrior > brave; ties and nothing
present both default to brave), making 1 ghost for a shaman, 3 for any other specialist, 6 for a brave
(`KindStats::ghost_cast`, each `UnitKind`'s own row). Each new ghost lands independently jittered up to `SCATTER`
(256) world units per axis from the cast point (`WorldEvent::SpawnGhosts`) — a loose scatter, no slot-finding or
terrain check. `status::GHOST_ARMY_MAX` (60) caps a tribe's living ghosts, all kinds together: a cast that would
push the total past it still spawns its full new batch, but first force-kills (`WorldEvent::DestroyGhost`,
`GameMap::destroy_ghost`) one existing ghost of the same count-tier (brave/shaman/specialist) — the lowest-id one
in that tier, `[ours]` for the exact tie-break, the trace doesn't pin it down. No duration of any kind:
`status::Statuses.ghost` is a plain, untimed `bool` — a ghost lasts until something destroys it or the cap above
retires it.

A ghost is destroyed outright everywhere a real unit would instead be wounded, converted, hypnotized or spared:
`GameMap::damage` (any `DamageKind`, including melee) skips `take_hit` and calls `destroy_ghost` instead, and never
counts as a kill (`apply_event`'s own tally only fires on an ordinary death); `effect::hurts`'s own Lightning/Lava
and Swarm shaman exemptions no longer cover a *ghost* shaman (confirmed by the user: lava kills a ghost shaman —
"has no real body", so the usual reason to spare the real one doesn't carry over; the same duplicate exemption
blast/panicking_blast's own push gating and lava's own panic halo each kept is dropped for a ghost too, for
consistency); `GameMap::change_owner` (preacher conversion, soul-convert) and `GameMap::hypnotize` destroy a ghost
instead of converting or capturing it (a ghost still consumes one of Hypnotism's `HYPNO_NUM_PEOPLE` candidate
slots first — its own predicate deliberately keeps excluding the *real* shaman only, admitting a ghost one).
`destroy_ghost` removes the unit outright, this same tick (`self.units.remove`, the same direct-removal shape
`tend_training`'s own trainee replacement already uses) — no corpse, no spirit rise, no reincarnation hook. The
original plays a sound cue and a short (0.67 s) generic flash where a ghost dies this way: the cue plays
(`SoundCue::GhostDie`), and ours puffs up mist there (`units::dust::ghost_puffs`).

Combat targeting is the one genuinely new mechanic: a ghost's own auto-attack scan (`spotting::first_seen`) is
restricted to an enemy ghost or an enemy shaman, instead of the normal "any enemy" rule (combat.md "Spotting").
Melee is otherwise ordinary; a ghost firewarrior's own bolt is cosmetic only (`firebolt::bolt_hit`): the throw
animation plays, nothing follows on arrival (combat.md "Firebolts"). A ghost never reaches a tribe's headcount,
the 200-population cap, the per-type count or mana income (`headcount::state_of`/`housing`/`mana_income`, a ghost
shaman included — strongly implied by the same exclusion, not independently traced at the income computation
itself). A ghost shaman is never the tribe's real one either: `GameMap::shaman_of`/`shaman_mut`, the reincarnation
snapshot, Armageddon's own "the losing tribe's shaman" strike, the AI's `AttackGoal::Shaman`, the AI script's
`IS_SHAMAN_IN_AREA` and worship's shaman-only totem/vault gating all exclude `statuses.ghost` from "the tribe's
shaman" — left deliberately unchanged, not traced either way: `send_in.rs`/`enter.rs`/`vehicle.rs`'s existing
"not a shaman" exclusions, which already keep out every `UnitKind::Shaman` regardless of `statuses.ghost`
(a ghost shaman shouldn't enter a building or board a vehicle either, as good a guess as the opposite). Own
invisible and ghost people are already drawn translucent (units.md "Status markers"), an enemy's
ghosts look like ordinary units to that enemy. Traced since (rev/spell-effects.md "Ghost Army mechanics"): the
cast uses the generic pipeline unchanged, `CAST_RELEASE` (6 turns) then a standard shot (1400 units per turn)
from the shaman, then the 5-turn controller, as ours; and an ordinary looker
finds and ranks a ghost exactly like a live unit, so nothing to change there. A ghost hacking at a building
never wears it down, nor shakes it (`GameMap::hack`, as the original). Dev: cast through the HUD
(`SpellKind::GhostArmy`). |

## Casting
Any randomness through `map::Lcg`, never `rand`. Mana cost, charges and cast range: "Original balance" below.
Every book spell is aimed on the ground: `Spell::at_point(kind, at)` builds the cast for every spell that needs
only the point (also used by the AI's own casting), and the client's `hud::spells::ground_spell` adds the three
that need more: Land Bridge (from the caster's cell to the target cell), Flatten (the exact point) and Erode (the
target cell). Range: `cast_range` (`SP_W_RANGE` by the caster's altitude band, `GameMap::altitude`,
+1/3 in a finished drum tower), none on a god level. Cast beyond it (`GameMap::in_cast_range`), the shaman walks to cast (`GameMap::walk_to_cast`, `cast_when_in_range`;
rev/spells.md "Walk-to-cast (person state 38) and move arrival"). On foot (`steer`) she plans no route: she
heads straight at the target point at her walking speed plus up to a quarter more (drawn once), re-aimed every 4
turns and turning at most 256/2048 a turn; a blocked step (a cell she cannot cross) waits while she is still turning,
else takes the first free of 11 sidesteps (±170 to ±1020 off her heading, the first side by her block count's parity,
at her speed then twice it) and holds it (count + 1) × (try pair + 1) / 2 turns (`steer::Detours`, rev/orders.md
"How long the way round is kept"), else she stands. She checks her range every 4th turn; in range, she stops for one
arrival turn, then casts it at the centre of the target's cell (`Spell::at_cell_centre`). The original never gives up on
its own (no timeout, no reachability test); ours, when she gets no nearer for `steer::NO_HEADWAY` 16 turns (boxed
in by our cliffs, `path::MAX_CLIMB`, stricter than the original's walkable quarters, units backlog "Steep ground"),
takes a planned route to the point nearest the target she can reach and casts if in range there, else gives up
(`[ours]`). A step is checked as taken, its length scaled by the slope ahead. Aboard a vehicle she waits and
casts on the first turn it is in range. No charge is used, nor needed, before: with none left once there, she walks on
`UNCAST_TURNS` (8) more, then stops (`Unit::walk_on_uncast`). Without a living shaman the spell takes effect at once;
nothing is cast while the shaman is off the ground. The range check, as the original's (rev/spells.md "Range", measured on
the tutorial's Blast lesson, `TUTORIAL_AT=blast`): a true square root to the target point from the caster's own
height; the target is the hovered unit's position, else the exact ground point under the cursor. There the
second-to-last red brave is out of range from where the script sets the shaman in the original too (7.43 cells
against 7.81); the original's shaman then walks down the ridge and casts about a cell lower. The band percents are
kept in 256ths, truncated (`altitude_scale`, band 4 is 119.9 %); her height is read on her cell's own fold
(`walkable::height_at`), which gives the original's 566 and 7.43 cells there.
Every spell flies from the shaman as a shot before it takes effect (`spell_shot`, `GameMap::spell_shots`; rev/spells.md
"From cast to effect"): it leaves her `CAST_RELEASE` (6 turns) into the cast, `LAUNCH_HEIGHT` (96) over her feet, and
flies straight at the target, 1400 units a turn (Blast's fireball 1000), ticked by `GameMap::tend_spell_shots` before
the effects. A cast carries the person it is on (`Command::Cast::on`): for the player, the person hovered on screen, the
frontmost whose drawn sprite rectangle holds the cursor (`units::selection::unit_in_sprite`, half as wide as tall
[guess]; never one inside a building, a drum tower's platform included); for a computer, the person standing on the
point it aimed at (`GameMap::person_at`). No distance rule (rev/spells.md "Range", "When a click is on a person"
[exe]); kept while she walks into range, dropped once that person is inside a building or dead. The shot follows
that person (`Spell::follows`: the original's homing list, rev/spells.md "From cast to effect", [exe];
the others keep the cast point). Where it lands the spell takes effect
(`GameMap::take_effect`), unless someone shielded of another tribe than the caster's, allied or not, stands on that cell:
Blast, Lightning, Whirlwind and Swarm shots then fly on to a random point 8 cells away, and again from there; the spell stays its
caster's all along (rev/spells.md "From cast to effect" [exe, measured]). A gift's spell (a stone
head's, a trigger's) has no shot. Drawn as the build ritual's standard shot (`site_shot.rs`), Blast's as a flame. A 1 s
cooldown follows any human cast; there is no per-spell cooldown (`SPELL_x_OPT_S` is not one).
Exposed spells, a decision (rev/spell-effects.md "Per spell"): burn (1) sets the target cell's trees alight and is
not castable in the original either - no `SpellKind`; bloodlust (20, hidden) gives the 6 nearest own followers ×3
damage, /8 damage taken and faster firewarrior reloads for 120 s - castable when granted; the original teleport
(21, hidden) moves the caster's own shaman - ours is the sandbox-only Teleport.
After every cast: update normals, walkability and destroy buildings on uneven/flooded ground.
Spells must only be cast through `Command::Cast` to stay deterministic.

## Whirlwind
`game_core::whirlwind`, an effect (`EffectKind::Whirlwind`), cast like a blast at once on release (no shot yet,
[todo](../todo/spells.md) "Casting"); it remembers where the caster's shaman stood. What the original does,
traced and measured (rev/spell-effects.md "Whirlwind mechanics", which has the derivation), and ours follows it
except where noted. One tick is one turn; distances in world units (512 per cell, heights 0..1024 per 4 cells).

Ours: the funnel's 16 segments (position, height, fixed frame, tint) are simulation state, re-placed every turn;
people caught are `Action::Whirled` (units.md), moved by `GameMap::tend_whirled` right after the effects, then
thrown into an ordinary `Tumbling`; branches and wood pieces carried are `GameMap::debris` (`whirlwind::Debris`),
ticked there too; dust puffs are their own 8-turn effects (`EffectKind::WhirlwindDust`). Our own choices: a
building is hit when its centre is in the cell; a thrown wood piece landing in the sea is lost. A carried wood piece
is drawn as it lies on the ground (`wood::wood_frame` [client]), a branch with its own sprites. Reported (by someone who played the original), followed here against the trace,
`[ours]` until a spec session settles them: over the sea the funnel and its dust turn water-coloured (`Tint::Sea`,
the same one-segment-a-turn climb; the trace's Direct3D build keeps the gold); it ends by shrinking from the top
with its bottom staying on the ground (no lift), with a water splash at its bottom every `SPLASH_EVERY` (4) turns
over the sea. A hard landing out of it costs everyone the same flat 700 as any other throw's
(rev/spell-effects.md "Whirlwind leftovers"; confirmed by the same player): a warrior outlives more of them than a
brave only because it has more life. Not done: bees caught,
plants (not modelled). Its sounds (`audio_world.rs` [client]): the wind loop, stopped 12 turns before the end,
the catch scream (`IntoWind`, a shaman's own scream) and the splash over the sea play; wood
torn off a building cracks (`WoodCrack`) and half the branches snap (`BranchSnap`). `WHIRLWIND=x,z WHIRLWIND_TICKS=N` in a shot.

### Rules
- Cast like a blast: aimed on the ground, range `SP_W_RANGE` 4096, released 6 turns into the cast jump. The effect
  starts at the target and remembers the shaman's position at cast (`origin`).
- Lifetime 224 ticks (18.7 s): 200 active, then 24 dissipating: one segment off its top a turn, every one left
  drawn 90 lower (`DISSIPATE`). It moves every tick, both phases, 120 units along
  its heading, over land and sea alike, its height snapped to the ground under it.
- Steering, a countdown re-aimed when it reaches 0:
  - first 100 ticks: heading = angle to the target ± up to 227 (2048 per turn, about ±40°), next re-aim in 1-7
    ticks: it circles within about a cell of the target (measured);
  - after: heading = angle from `origin` to itself ± up to 426 (±75°), next re-aim in 1-31 ticks: it drifts away
    from where the caster stood.
- Every active tick it acts on every unit in the cell under its funnel's bottom segment (below, "Drawing"; the
  bottom wanders about 1/8 cell around the centre, so it is usually the centre's cell):
  - person, any tribe including the caster's: lifted (below) unless an angel of death, shielded or already lifted;
    one inside a building is put out first;
  - building, except library and prison: 2 chances in 8 to lose one load of wood (100), dropped as an unowned wood
    pile at the building; losing a stage sends that stage's pieces flying as debris; at no wood left it is
    destroyed (ashes);
  - tree: 4 chances in 8 to lose 100 wood (shrinks, gone at 0); while it still had 100 or more, a branch tears off
    and is carried like a person;
  - plant: deleted; wood pile: carried like a person;
  - vehicle: a simple blast at it (radius 5 cells, the Blast/Lightning push);
  - an insect-plague bee: caught (what the swarm then does is not traced).
- Carrying, the same for people, wood piles and branches: a step counter `n` (people start at a random 0-7, piles
  and branches at 0) goes up by 1 a tick; while `n < 19`:
  ```text
  rise   = 19402 n / 256                 # ≈ 75.8 n
  height = ground under the whirlwind + rise + random(0..75) − 37, never lower than the carried thing already is
  radius = 255 rise / 1440               # ≈ 0.18 rise: 241 at n = 18
  angle  = 323 n                          # 2048 per turn, ≈ 57° more each tick
  position = whirlwind centre + radius (cos angle, sin angle)
  ```
  At `n = 19` (people: also as soon as the whirlwind stops being active; piles and branches: when it is gone) it is
  thrown: velocity reset, a 192 push at a random angle and 230 upwards, then ordinary flight ("Physics"); a hard
  landing costs a person `FALL_OUT_OF_WW_DAMAGE` (700), with the whirlwind's tribe as the attacker. A branch
  disappears on landing, a pile stays where it lands. People are lifted 11-18 ticks per catch. A thrown person
  still in the bottom segment's cell next tick is caught again, keeping its height (it never goes down while
  carried): several catches keep it circling higher (measured: 1560, 1860, 2058, 2334 above sea level).
- Dissipating (last 24 ticks): no more catches, everyone carried is thrown, the column lifts off (below).

### Drawing
The whirlwind itself has no picture: it is drawn as 16 stacked segments plus a dust trail. Every tick:
```text
p = whirlwind position, height + 1440 + lift          # lift 0 while active
for segment i = 0 (top) .. 15 (bottom):
    p.x += J(); p.z += J(); p.height −= 90; segment i at p
    colour[i] = colour[i + 1]                         # last tick's colour of the segment below
colour[15] = class of the ground under the bottom segment
J() = one of −20..−13 or 12..19 at random (never 0)
```
- Segment `i`: hfx sprite `1136 + (phase − i) % 16`, `phase` picked once at cast (each segment keeps its frame for
  the whole life: the column does not spin, it only jitters), camera-facing, anchored at its bottom centre, width
  scale `512 / (i + 1)` / 256 (2×, 1×, 0.67×, ... 0.125× from top to bottom), height 1×. With no jitter the
  segments sit 1350, 1260, ... 0 above the ground.
- Sprites 1136-1151 (80 × 50) are alpha sprites (`blend::is_alpha_sprite`): a faint horizontal ring of swirling
  air, every pixel tint 2 with its own strength, drawn as tint colour at opacity strength / 15. The game shows
  tint 2 gold, #E7B33F (it colours them through `data/alpha.dat`, not the level's `al0-X`, whose tint 2 is
  cream). Correction: `alpha.dat` is the original's fallback when it cannot find the level's `al0-X`, which
  happened in the measuring rig; normally the funnel is cream, brown over land and cyan-grey over sea
  (rev/spell-art.md "Alpha tables and colour classes").
- Colour class from the ground: sea, or ground blend 0x7F or less, or 0xC9-0xD4: no change (measured: the same
  gold over dark land and over sea); blend 0x80-0xC8: the sprite multiplied by #FF2500 (red-orange, ≈ #E71A00);
  above 0xD4: by #DB8707 (orange, ≈ #C65F02). The bright-ground tints come from the code, not seen live. A change
  climbs the column one segment per tick (16 ticks bottom to top) and climbs back the same way.
- Dust: every tick a puff on the ground under the bottom segment: sprites 1152-1159 (80 × 41, alpha, tint 2: the
  same gold), one frame per tick, 8 ticks, does not move; so about 8 puffs trail behind it. Over sea each puff is
  a water splash sound instead of silence.
- Lifted people: the flung pose (`PersonAnim::Flung` 19, wildmen `WildmanAnim::Flung` 31, the shaman's flying
  anim 61), drawn at their carried position (`Pose::Flung`); branches: sprites 1584-1592 (60 × 40, alpha, dark tints 8-15), one
  frame per tick.
- Dissipating: the top segment is removed every tick and the rest keep their heights, so the bottom stays on the
  ground while the column shortens from the top over 16 ticks; the last 7 ticks show only the dust. The original
  also drops every remaining segment by one step (90) as it starts, the bottom one at −90 (rev/spell-effects.md
  "Dissipation, as drawn" in "Whirlwind mechanics"; ours keeps them where they were).
- Sounds: a wind loop restarted every active tick, stopped 12 ticks before the end; a scream
  when a person is caught (the shaman's own); a wood crack when a building loses a stage; a branch snap.

## Effects (`game_core::effect`)
In the original a cast flies a shot to the target, which spawns reusable components there (rev/spells.md
"From cast to effect", "Components"); the components do the work. Ours: `GameMap::effects`, a `Registry<Effect>` (by
`Id<Effect>`) of `Effect` (caster's tribe, position, `left` turns, `EffectKind` with only its own data), ticked once per turn before the
units (`GameMap::tend_effects`, architecture.md "The tick"). An effect reads the map and returns `WorldEvent`s (`event.rs`):
`Damage` (with the caster's tribe as `from`, through `GameMap::damage`, the one place for immunities: shielded units, the caster's own tribe for a
blast), `DamageVehicle` (`GameMap::damage_vehicle`, enemies only), `Push` (`Unit::fling`; not the shielded, but for a bolt or a blow), `SpawnEffect` (a new effect, ticking from the next turn), `Terrain`
(raise, flatten, land bridge). `SetFire` burns a building (`fire`, buildings.md "Damage and repair"). `BurnCell` sets a cell's trees alight (`Tree::ignite`). `Panic` sets the person running (`Action::Panicking`: out by the door first when inside, then `PANIC_SPEED` 110 at a random heading for `PANIC_TICKS` 64 turns, a quarter turn left when the way is blocked, no orders meanwhile; a guess: the original's turning not traced). `Raid` is routed but does nothing yet. An effect never holds another
object's state: a unit it panics or sets on fire counts down its own state.

### Panic from spells
Panic (the original's person state 26) is real: entering it forces a 64-turn random-heading run at speed 110, not
only the scorched/fire-trail look (rev/spells.md "Components", "Blast push and flight"; resolved statically,
no live check). Which spells cause it, three independent gates:
- a blast panics only when its own instance flag is set: set by Firestorm's impact blast ("Per spell" row 8), not
  by Lightning's companion blast. So Lightning panics nobody near the strike: its only panic is the eviction from
  the building it set alight, 8 turns later (unconditional, buildings.md "Damage and repair"). No panic radius for
  `EffectKind::Lightning`. Firestorm's is the only one (rev/fire.md "Blast panic flag and burning people"): Blast's and
  the volcano fireballs' only push.
- Swarm does not use that flag (rev/spell-effects.md "Insect plague"): every 64 turns it raids a nearby enemy
  building (occupants evicted one at a time, panicked, then damaged, up to 3 times); every 8 turns it scans its
  3 × 3 cells for enemy persons (shamans and angels excluded by a type table), skips one already being removed this
  tick (a general re-entrancy guard bit, also checked by Angel of Death's area panic and preacher eviction), deletes
  a ghost outright, and otherwise panics it and deals exactly `SWARM_PERSON_DAMAGE` 100.
- the building eviction (fire, a raid) panics unconditionally.

### Fire lengths
A burning tree (`Tree::burning`) lasts `tree::BURN_TICKS` (76, traced), losing 4 wood a turn (`BURN_DRAIN`) and
dropping to size 0 once at 100 or less, the flame going on to the end of the 76 turns (rev/fire.md "Ground
fire, ignited trees, and a burning building's flame"; the original deletes the tree there, leaving a dormant stump).
An earlier version of this section had 127 turns, a guess. The ground fire (`ground_fire`) burns 24 turns from
Lightning (`LIGHTNING_TICKS`), 22 from a Firestorm fireball on land (`FIRESTORM_TICKS`); the original's is a scenery
object (class 5 type 0xA), not an effect.

A burn cell (7/0x05: Blast, Lightning, lava, a firebolt; `WorldEvent::BurnCell`, `GameMap::burn_cell_at`) sets the
cell's trees alight and burns its plants and wood pieces away at once, each leaving a ground fire where it stood:
`tree::BURN_TICKS` for a plant (the traced length for an ignited tree or plant), `ground_fire::WOOD_PIECE_TICKS`
(9) for a wood piece [ours: neither has a burning state of its own; a pile of 100 wood is gone after its first turn
by the shared burn helper's 100-wood floor, so a short flame]. `GameMap::flammable` decides whether the burn cell
lights a bare-ground fire instead [ours: the original's burn cell never does; only Lightning's strike lights one
when it set nothing alight, and every Firestorm fireball on land, rev/fire.md "Blast's own cast chain"]. Camp fires are not set alight. Still missing (same section): the companion smoke,
ember and settling-ash objects, and one independent fire object rather than flames parented to the structure.

## Spell book (`game_core::spell_book`)
Per player (`GameMap::tribe_state[owner].spells`, `tribes::TribeState`): one `SpellSlot` per `SpellKind` with `Availability` (Hidden / Discoverable / Provided { shots } /
Known / Unlimited: cast at will, used by sandbox spells), `charges` (`SpellStats::max_charges`, from `SP_1_OFF_MAX_<X>`, "Original balance"; no cost-banded guess remains)
and `recharge` mana.
`charge(mana)` shares mana between the spells taking it (known, not full, not paused: `set_paused`; "Mana" below), `drain`
takes some back; `cast(kind)` consumes a charge or a
provided shot, `discover(kind)` turns "?" into Known, `learn(kind)` (a vault's reward) makes it Known with one
charge more than it had, below its cap, never a refill, known already or not (rev/spells.md "Spell grants: vaults,
Bloodlust, hidden spells"). Integer only, deterministic.
Provided shots (a totem's or a vault's one-shot gift, `one_more_shot`) never recharge and cannot be paused; each gift
adds a shot, up to the spell's charge cap; to a known spell it adds a charge instead, marked `gifted` (its own pip,
used first). The last shot used leaves the slot empty (Hidden), even when it
was "?" before the gift: "?" means not discovered, and the gift showed the spell, so it does not come back. The engine owns it: casts
(`Command::Cast` for a spell aimed at a spot, through `Spell::kind`; `Command::CastSelf` for one not implemented yet,
just the cast animation with no effect) use a charge and are ignored without one, `Command::PauseSpell` pauses,
rewards go to their tribe's book. The one remaining terrain brush, `Raise` (`Spell::kind` None: editor and dev
only), uses no book. The view only reads it (ui-and-editor.md).

## Mana (`game_core::mana`)
Per player (`GameMap::tribe_state[owner].mana`): `ManaPool { bank, incoming, debt, received, used, advisor_eta, reservoir }`,
amounts as `Mana`. As in the original [exe] (rev/economy.md "Mana distribution and cast cost"), the entry points:
- `add(amount)`: mana gained during the turn (a reward) only goes to `incoming`;
- `spend(amount)`: mana lost or paid (a computer's cast without a charge, a shaman's death) only goes to `debt`;
- `tick(now, income, book, stores, by)`, once per turn from `GameMap::tick`: `income` (`GameMap::mana_income`,
  huts-and-training.md "Mana" rule 7) every 4 turns (`balance::Income::update_every`, rev/economy.md "Income"), then
  what the reservoir releases (below), then `distribute`. Only this changes the bank, the poured mana and the stores.

`distribute`: a training building making nothing refunds its store first (`Production::refund`), then `incoming` and
`debt` are settled against each other.
- Mana left to give: half of it offers the training buildings still making something a share each
  (`production::charge`, huts-and-training.md "Mana"). A computer player banks the rest (capped at `MAX_MANA`): its
  spells never charge from income. A human's rest charges the spells (`SpellBook::charge`): split evenly between
  the spells taking mana, in spell number order; a spell that fills hands its leftover back and the whole is split
  again; otherwise the odd mana is lost, and so is a share of less than one each. With no spell charging, a second
  share tops the stores up (`production::top_up`); what is left is lost: **a human tribe never banks**.
- A debt: a computer pays it from its bank. A human's training buildings making something give back up to half of
  it (`production::take_back`), the poured mana the rest (`SpellBook::drain`), paused spells included, never a
  charge; what they do not hold is dropped.

A human's cast takes one charge and no mana. A computer's takes a charge too when there is one, else the spell's cost
from its bank (`GameMap::has_cast`, `use_charge`), for a learned spell. As the original: its per-spell flag allows
every spell but Burn (which is not castable at all, rev/economy.md "Mana distribution and cast cost").

`GameMap::mana_held(tribe)` is what the tribe has: the bank for a computer, the poured mana plus the training stores
for a human (the original's own base for the shaman's death). Our panel's strip and the status screen show it.

`wasted` is set by a distribution with mana to give, no training unit taking any, no spell taking mana and a
known spell not full paused (rev/economy.md "Mana distribution and cast cost", "nowhere to go"), cleared by the
next one: the HUD mana bar flashes (ui-and-editor.md "Original panel"). Every spell simply full wastes silently.
`received` is the last income, `used` what went into spells since then. On an original level every tribe starts with
`START_MANA` in `incoming`, read from `constant.dat`: a computer banks it, a human's charges its spells.

Tips (`GameMap::advise_on_mana`, `Messages::tip`), each an information message once a game, for the local player,
never in the tutorial: text 1187 when mana is `wasted`; text 605 from turn 1440 when the bar's target × 38 / 256 is
at least the last income (`ManaPool::charges_too_slowly`). Our own words without the original's texts
(`messages/book.rs`).

Delayed mana (`give_delayed`, `mana::Reservoir`, rev/economy.md "Reservoir"): each gift adds to `held` and
restarts a wait of 1000 turns (`RESERVOIR_DELAY`), 50 in a multiplayer game (`GameMap::multiplayer`,
`reservoir_delay`); once it ends, `held` flows into `incoming` every turn at a rate fixed from the amount left
when the release starts (`release_rate`: amount / 24, at least 1, below 36 000; 1500 up to 361 500; amount / 240
above). Two gifts go through it, as in the original: the shaman killer's share (`GameMap::shaman_died`, today 0 %,
below) and a mana discovery or worship gift (`Reward::Mana`, `worship.rs`); nothing else. See rev/economy.md "Reservoir".

Shaman death (`GameMap::shaman_died`, rev/economy.md "Shaman death"): caught at the end of whatever tick
kills her (melee, a spell, drowning, stranded, lava...) by comparing alive-before/alive-after, since `Unit::die`
sets `Action::Dying` synchronously wherever damage is dealt rather than through a tick-returned event. Her tribe
loses `SHAMEN_DEAD_MANA_PCT_LOST` (25 %, file and exe agree) of `mana_held`, as a debt the same turn's distribution
takes. The killer's own share (`SHAMEN_DEAD_MANA_PCT_GAIN`), given to the other tribe that hit her last through its
reservoir, is exe-confirmed **0 %, not the file's 25 %**, so today nothing reaches the killer; it still goes through
the reservoir, so a later finding that the file's 25 % governs is a one-constant change.

The HUD mana bar (`hud/mana.rs`, `ManaPool::advisor_fraction`) shows no amount (rev/economy.md "The mana bar (HUD)"):
full until a first spell charges, then `received` against `advisor_eta` × 456 / 256. `advisor_eta` is recomputed by each
distribution of a human's mana while a spell charges, and kept otherwise: the costliest charging spell's cost, times
how many charge, over the income periods in its `advisor_seconds` (`SPELL_<X>_OPT_S`), plus the share of the income one
training building is offered. Our placeholder costs (`--no-original`) are about 250 times smaller than the original's:
the bar counts them at the original's scale (`SpellSlot::advisor_cost` [ours]), else its target rounds to nothing.
Our own panel draws a fill/track bar: the tribe's own accent colour (`sites::tribe_color`) filled, a fixed colour for
the rest, no flash.

`GameMap::mana_income(tribe)` (`headcount.rs`, huts-and-training.md "Mana" rule 7): sums each living follower's
busy or idle rate (`MANA_BUSY_BRAVES`/`_IDLE_BRAVES` 15/4, `MANA_BUSY_SPECIALS`/`_IDLE_SPECIALS` 5/4 for warrior,
spy, firewarrior, preacher; busy `[ours]` meaning housed or working, `headcount::state_of`) plus the shaman's own
flat `MANA_F_SHAMEN` 30 regardless, then scales by `HUMAN_MANA_ADJUST` (×1.25), or `COMPUTER_MANA_ADJUST` (×0.5) for a computer player.
Replaces the old fixed `mana::INCOME` placeholder, which charged every spell in a single income tick regardless of
population (checked live: a lone shaman now charges Blast, 4 charges at our placeholder cost 40, in about 11 s).
`received` and `used` are kept but not drawn (available for a tooltip).

`SpellStats` (`cost`, `max_charges`, `advisor_seconds`, `range`): a spell's balance, resolved once per
`SpellSlot` at construction (`SpellStats::default_for`, our own numbers — "Original balance" above except
`cost`, kept as a placeholder, constants.md "Use here"). `GameMap::load_original` then tries the sibling
`constant.dat` next to the level's own `.dat` (`pop3_format::constants::Constants::load`, silently keeping
the defaults on any failure — missing file, wrong format); when it parses, `SpellBook::apply_constants`
corrects every slot's `stats` from the real file (`SpellStats::from_constants`, a key-by-key override: a
partial or modded file only changes what it actually defines), then `fill()` runs again so starting charges
reflect any corrected `max_charges`. No other constructor touches this, so `--no-original` always gets the
defaults.

Two peers resolving `SpellStats` differently (a different install, or one with and one without) would silently
diverge mid-match: `SpellBook::constants_hash()` hashes every spell's resolved `cost`/`max_charges` (not
`advisor_seconds`/`range`, which can't desync anything - HUD pacing and a locally-checked cast range) for
comparison at game start (`game_net::Message::Handshake`, multiplayer.md "Wire format"). Not yet wired into an
actual join: there is no network driver or host/join flow to call it from yet ([multiplayer backlog](../todo/multiplayer.md) "Network driver").

`SpellBook::from_level(header, level)`: the header's `SpellsAvailable` panel spells are Known with full charges.
`GameMap::load_original` then empties every tribe's, and gives each computer tribe its own `cpatr` file's book
instead (`SpellBook::from_cpatr`, the file numbered as its script, `ai_script::load_cpatrs`): the spells of its mask
(bytes 80-83) known, at its charge bytes (100 + model, low nibble; 0 in every shipped file), not the header's
(rev/economy.md "Start", "Where each tribe's starting spell record comes from" [exe]). It pours `START_MANA`
(`constant.dat`'s, else ours) into every tribe's `incoming`, so the first distribution charges the player's: Blast
alone starts with 3 of 4, and fills the computers' banks, which pay their casts while they have no charge [ours: the
original charges a computer's spells from it too, its leftover banked]. A computer's buildings come
from the same file (bytes 84-87, `BuildBook::from_cpatr`): on level 22 the header allows the player none, the
computers all of them. The vehicles masks (132-133) are read by nothing yet. The spell discoveries (`DiscoveryType 11`) not already
known are Discoverable, each slot keeping its own thing's availability (`SpellSlot::discovery_availability`, see
"Discovery things" below for the byte) for `discover` to read once it is actually found: a `Once` discovery
becomes `Provided { shots: 1 }` (a single free use, same as Volcano's own `demo()` loadout), `Permanent` and
`ThisLevel` both become `Known` - there is no cross-level save/progression system yet to make them differ from
each other, so a discovery's `Known` state today never survives past the level it was found on regardless of
which of the two it is. Given to every
player of an original level (`TribeState::spells`); generated maps and levels without a header get
`SpellBook::demo` (every tile state), the sandboxes `SpellBook::sandbox` (plus Teleport, unlimited). Armageddon (bit 18) is special: the
campaign's last spell, discovered in levels 17 and 18 and in the masks from level 19 on, always with Convert (17).
Many levels also set bits 18, 20 and 21 among leftover bits (levels 1-4, 7, 13, 14, 16, 18-21, 23...); the
original un-learns every hidden spell (18, 20, 21) and Burn from a single-player header at load
(rev/spells.md "Spell grants: vaults, Bloodlust, hidden spells"), so the header's Armageddon bit never
counts there; ours (`known_in_header`) takes Armageddon next to Convert. The panel keeps a tile for it.
Convert follows the same campaign path: absent from levels 1-3 (level 1 has no wildmen; levels 2 and 3 only have
the wildmen around the player's site, converted for free, see units.md), single-shot discoveries
in levels 4 and 5, a permanent one in level 6, in every mask from level 7 (except level 22, the shaman alone).

## Original spells (levels and scripts)
Spell model numbers, as used by discovery things, the level header masks and AI scripts (names from the ALACN
world editor, checked against the campaign's discoveries, see level-format.md):

| Model | Spell | Model | Spell | Model | Spell |
|---|---|---|---|---|---|
| 1 | burn | 8 | firestorm | 15 | flatten |
| 2 | blast | 9 | ghost army | 16 | volcano |
| 3 | lightning | 10 | erode | 17 | convert |
| 4 | tornado (whirlwind) | 11 | swamp | 18 | armageddon |
| 5 | swarm (insect plague) | 12 | land bridge | 19 | magical shield |
| 6 | invisibility | 13 | angel of death | 20 | bloodlust |
| 7 | hypnotism | 14 | earthquake | 21 | teleport |

`SpellKind::model()` / `SpellKind::from_model()` map them; `from_model` returns every spell but Teleport (model 21,
kept only for reference: our `Teleport` is a sandbox spell) and Burn (model 1, no `SpellKind` of its own): models
2-19 are the panel's 18 spells, plus Bloodlust (20) so a discovery thing can still grant it, even though
`known_in_header` keeps the header's own mask from ever giving it ([todo](../todo/spells.md) "Casting"). Our costs
(`SpellStats::cost`, "Mana" below) are placeholders on another scale (blast 40) even when a real install's
numbers load, by design; the original ones are under "Original balance".

The editor also names models 23-30 (hill, rise, valley, dip, place tree, clear mapwho, place shaman, place
wild) but can't place them: unverified.

How a level grants spells:
- **Level header** `SpellsAvailable`: bit N = spell N, known from the start. `SpellsNotCharging` uses the same bits.
- **Discovery things** (general model 2, `DiscoveryType 11`, `DiscoveryModel` = spell): availability 1 permanent,
  2 this level, 3 once ("one shot"). A spell discovered in a level shows up in the start mask of later levels.
- **Mana discoveries**: `DiscoveryType 6`, model 3, 50 000 mana.
- **AI scripts** can give spells or one-shots and set spell costs (see ai-scripts.md).

Land bridge effects in the levels store their target cell (see level-format.md).

## Original balance (`constant.dat`) [files]
Decoded from `levels/constant.dat`, see constants.md for the file. Names are `P3CONST_` + the column's prefix and
the spell's suffix.

| Model | Spell | Suffix | Cost `SPELL_` | Charges `SP_1_OFF_MAX_` | `SPELL_x_OPT_S` | Range `SP_W_RANGE_` (cells) |
|---|---|---|---|---|---|---|
| 2 | blast | `BLAST` | 10 000 | 4 | 30 s | 3072 (6) |
| 3 | lightning | `BOLT` | 80 000 | 4 | 180 s | 6144 (12) |
| 4 | tornado | `WWIND` | 90 000 | 3 | 180 s | 4096 (8) |
| 5 | swarm | `PLAGUE` | 40 000 | 4 | 45 s | 6144 (12) |
| 6 | invisibility | `INVIS` | 50 000 | 4 | 120 s | 4096 (8) |
| 7 | hypnotism | `HYPNO` | 85 000 | 3 | 240 s | 4096 (8) |
| 8 | firestorm | `FIREST` | 400 000 | 2 | 180 s | 4096 (8) |
| 9 | ghost army | `GARMY` | 18 000 | 4 | 60 s | 4096 (8) |
| 10 | erode | `EROSION` | 210 000 | 2 | 240 s | 4096 (8) |
| 11 | swamp | `SWAMP` | 100 000 | 3 | 180 s | 4096 (8) |
| 12 | land bridge | `LBRIDGE` | 70 000 | 4 | 180 s | 5120 (10) |
| 13 | angel of death | `AOD` | 510 000 | 1 | 300 s | 3072 (6) |
| 14 | earthquake | `QUAKE` | 175 000 | 2 | 240 s | 4096 (8) |
| 15 | flatten | `FLATTEN` | 125 000 | 3 | 240 s | 4096 (8) |
| 16 | volcano | `VOLCANO` | 800 000 | 1 | 300 s | 3072 (6) |
| 17 | convert | `CONVERT_WILD` (`CONVERT` for charges) | 10 000 | 4 | 300 s | 8192 (16) |
| 18 | armageddon | `ARMAGEDDON` | - | 1 | 60 s | - |
| 19 | magical shield | `SHIELD` | 60 000 | 4 | 120 s | 4096 (8) |
| 20 | bloodlust | `BLOODLUST` | - | 4 | 120 s | 4096 (8) |
| 21 | teleport | `TELEPORT` | - | 4 | 120 s | 65 536 (128) |

Reading the columns:
- Cost is the mana of one cast ("Mana cost of firing spell" in the file's comments). The AI scripts read it as
  `INT_M_SPELL_x_COST`.
  - Armageddon, bloodlust and teleport have no cost entry.
  - Mana: start 30 000, cap 1 000 000, updated every 4 turns (the file's `MANA_UPDATE_FREQ` 15 is never read, rev/economy.md "Income"). Income is scaled by
    `HUMAN_MANA_ADJUST` 125 % for humans and `COMPUTER_MANA_ADJUST` 50 % for computer players.
  - A shaman's death loses 25 % of her tribe's mana, and her killer gains 25 % (`SHAMEN_DEAD_MANA_%_LOST/GAIN`),
    after a 1000-turn delay [files]. Correction [exe]: the exe's own killer share is 0 %, so only the loss applies
    ("Mana" above, rev/economy.md "Shaman death").
- Charges: `SP_1_OFF_MAX` ("one-off max") is how many charges a spell holds, the panel's 1-4 count [exe]. Fixed:
  `SpellStats::default_for`'s `max_charges` now reads this table directly (`game_core::spell_book`), no longer
  derived from the cost (which used to get tornado, hypnotism, swamp and flatten wrong, at 4/4/2/4 instead
  of the file's 3 each).
- `_OPT_S` is in seconds per the comments. It is not a recharge or cooldown time: the original only reads it in the
  advisor's mana bookkeeping, and no per-spell cooldown exists, only a 1 s cooldown after any human cast [exe].
- Range is the cast distance from the shaman in world units (512 per cell).
  - It is scaled by the caster's altitude: `ALT_BAND_0..7_SPELL_INCR` give 80, 90, ..., 150 % from the lowest
    band to the highest.
  - Firewarriors' shots use the same scaling (`ALT_BAND_x_SUPER_INCR`).
  - The caster's band is `clamp(z >> 7, 0, 7)`, 128 height units per band, interpolated linearly to the next
    band [exe]. A shaman in a finished drum tower gets +1/3.
  - Teleport's 65 536 (128 cells) is the farthest any point can be along one axis of the 256-cell torus, so it
    reads as "no limit". Every other range is 6-16 cells. The original checks the range in the interface and the
    shaman's walk-to-cast, not again when the command runs [exe]; our sandbox teleport has no range limit.
  - Convert has the longest real range (16 cells), and blast, angel of death and volcano the shortest (6).

Effect constants:
| Constant | Value | Meaning |
|---|---|---|
| `HYPNO_COUNT_X8`, `INVISIBLE_COUNT_X8`, `SHIELD_COUNT_X8`, `BLOODLUST_COUNT_X8` | 55, 180, 180, 180 | duration in turns / 8 (440, 1440 turns) |
| `HYPNO_NUM_PEOPLE`, `INVIS_NUM_PEOPLE`, `SHIELD_NUM_PEOPLE`, `BLOODLUST_NUM_PEOPLE` | 6 each | people affected per cast |
| `LIGHTNING_NUM_KILLS` | 6 | at most this + 1 people killed in the target cell [exe] |
| `SWARM_PERSON_DAMAGE` | 100 | |
| `FIRESTORM_DURATION` | 220 | turns (18.3 s): one fireball every 4 turns [exe] |
| `LAND_BRIDGE_MAX_CHANGE`, `LAND_BRIDGE_DURATION` | 256, 64 | height change limit, build time |
| `AOD_KILL_COUNT`, `AOD_DURATION`, `LIFE_AOD`, `BLAST_DAMAGE_AOD` | 40, 2500, 10 000, 10 | the angel: kills, lifetime (turns), hit points; the exe's matching constant is `SW_BLAST_DAMAGE_AOD` (firewarrior shots against an angel, % of `SW_BLAST_DAMAGE`), so this unprefixed file name may not apply (unverified) |
| `BLOODLUST_DAMAGE_X`, `BLOODLUST_HEALTH_X`, `BLOODLUST_SW_BLAST_X` | 3 each | multipliers |
| `DME_RESTORE_TIME` | 6000 | unknown |
| `LSME_DURATION_SECS` | 120 | length of the timed landscape-shaping mode, where erosion, land bridge and flatten get 5 charges [exe] |
