//! People going in and out by the door a building's model really has (docs/specs/buildings.md "Doors", "The model's
//! own doorway"). The simulation walks everyone straight between the building's door point and its middle, whatever
//! the model: only the picture bends that line, through the model's `Door` marker. Nothing here is simulation state.

use crate::blueprint::turn_local;
use bevy::prelude::*;
use game_core::building::{Building, BuildingId, BuildingKind, Stage};
use game_core::map::GameMap;
use game_core::unit::{Action, Unit, UnitKind};
use pop3_format::WORLD_UNITS_PER_CELL;
use std::collections::HashMap;

/// The map's side, cells.
const MAP: f32 = 65536.0 / WORLD_UNITS_PER_CELL as f32;
/// How far in front of the doorway (cells) people line up with it, to cross it square on.
const FRONT: f32 = 0.35;
/// How far past the doorway (cells) someone going in a built building is out of sight.
const OUT_OF_SIGHT: f32 = 0.15;

/// The doorway of each building drawn with a model that says where it is, by building id: the middle of its
/// threshold in the building's own frame (cells).
#[derive(Resource, Default)]
pub struct Doorways(pub HashMap<BuildingId, Vec2>);

/// The way in, in the building's own frame (cells): from the simulation's door point, in front of the
/// doorway, over its threshold, to the middle.
struct Way([Vec2; 4]);

impl Way {
    fn new(outside: Vec2, sill: Vec2, middle: Vec2) -> Way {
        // The door side is -z: `front` is never further out than the door point, nor behind the threshold.
        let front = Vec2::new(sill.x, (sill.y - FRONT).max(outside.y).min(sill.y));
        Way([outside, front, sill, middle])
    }

    /// Where someone the simulation has at `at` is drawn, and how far past the threshold (negative before it). How
    /// far along the straight line they are is how far along the way they are drawn; what they are aside of that
    /// line is kept at both ends and gone at the threshold.
    fn drawn(&self, at: Vec2) -> (Vec2, f32) {
        let [outside, front, sill, middle] = self.0;
        let line = middle - outside;
        let along = ((at - outside).dot(line) / line.length_squared().max(1e-6)).clamp(0.0, 1.0);
        let aside = at - (outside + line * along);
        let to_sill = outside.distance(front) + front.distance(sill);
        let total = (to_sill + sill.distance(middle)).max(1e-6);
        let done = along * total;
        let mut left = done;
        let mut drawn = middle;
        for leg in self.0.windows(2) {
            let length = leg[0].distance(leg[1]);
            if left < length {
                drawn = leg[0].lerp(leg[1], left / length);
                break;
            }
            left -= length;
        }
        let past = done - to_sill;
        let room = if past < 0.0 { to_sill } else { total - to_sill };
        let kept = (past.abs() / room.max(1e-6)).min(1.0);
        (drawn + aside * kept, past)
    }
}

/// The building `u` is going through the door of: the one it is in or walking in or out of, or an attacker on its way
/// to its middle.
pub fn passing(u: &Unit) -> Option<BuildingId> {
    match u.action {
        Action::BreakingIn {
            building,
            to_middle: true,
            ..
        } => Some(building),
        _ => u.inside.map(|i| i.building),
    }
}

/// Where `u`, going through the door of `building` (`passing`), is drawn when the simulation has it at `at` (map
/// cells), and whether the walls hide it by now. `at` itself, in sight, when the model has no known doorway.
pub fn through(
    map: &GameMap,
    doorways: &Doorways,
    building: Option<BuildingId>,
    u: &Unit,
    at: Vec2,
) -> (Vec2, bool) {
    let Some((b, &sill)) = building.and_then(|id| map.building(id).zip(doorways.0.get(&id))) else {
        return (at, false);
    };
    let local = |world: (u16, u16)| {
        let unit = WORLD_UNITS_PER_CELL as f32;
        to_local(b, Vec2::new(world.0 as f32, world.1 as f32) / unit)
    };
    let way = Way::new(local(b.door()), sill, local(b.middle()));
    let (drawn, past) = way.drawn(to_local(b, at));
    // A prison's shaman stays in sight (`units::hidden_inside`).
    let walks_by = u.inside.is_some()
        && matches!(
            u.action,
            Action::Walking { .. } | Action::Stranded { .. } | Action::Entering { .. }
        )
        && !(u.kind == UnitKind::Shaman && b.kind == BuildingKind::Prison);
    let hidden = walks_by && b.stage() == Stage::Built && past > OUT_OF_SIGHT;
    (to_map(b, drawn), hidden)
}

fn centre(b: &Building) -> Vec2 {
    let (x, z) = b.centre();
    Vec2::new(x as f32, z as f32) / WORLD_UNITS_PER_CELL as f32
}

/// A map position (cells) in the frame of `b`, the shortest way round the map.
fn to_local(b: &Building, at: Vec2) -> Vec2 {
    let near = (at - centre(b) + MAP / 2.0).rem_euclid(Vec2::splat(MAP)) - MAP / 2.0;
    turn_local(near, (4 - b.facing / 2 % 4) * 2)
}

fn to_map(b: &Building, local: Vec2) -> Vec2 {
    (centre(b) + turn_local(local, b.facing)).rem_euclid(Vec2::splat(MAP))
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::tribes::TribeId;
    use game_core::unit::Inside;

    const OUT: Vec2 = Vec2::new(0.0, -1.6);
    const SILL: Vec2 = Vec2::new(0.4, -0.7);

    fn near(a: Vec2, b: Vec2) -> bool {
        a.distance(b) < 1e-3
    }

    #[test]
    fn the_way_goes_over_the_threshold_and_keeps_both_ends() {
        let way = Way::new(OUT, SILL, Vec2::ZERO);
        assert!(near(way.drawn(OUT).0, OUT) && near(way.drawn(Vec2::ZERO).0, Vec2::ZERO));
        let steps: Vec<_> = (0..=200)
            .map(|k| way.drawn(OUT.lerp(Vec2::ZERO, k as f32 / 200.0)))
            .collect();
        assert!(steps.iter().any(|(p, _)| p.distance(SILL) < 0.02));
        for w in steps.windows(2) {
            assert!(w[0].0.distance(w[1].0) < 0.03, "no jump: {:?}", w);
        }
        for (p, past) in &steps {
            if (-FRONT..0.0).contains(past) {
                assert!((p.x - SILL.x).abs() < 1e-3, "square on: {p}");
            }
        }
    }

    #[test]
    fn someone_aside_of_the_line_still_goes_through_the_doorway() {
        let way = Way::new(OUT, SILL, Vec2::ZERO);
        let aside = Vec2::new(0.5, 0.0);
        assert!(near(way.drawn(aside).0, aside), "where it stood inside");
        assert!(near(way.drawn(OUT + aside).0, OUT + aside));
        let (p, past) = (0..=1000)
            .map(|k| way.drawn(aside.lerp(OUT, k as f32 / 1000.0)))
            .min_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
            .unwrap();
        assert!(past.abs() < 0.01 && p.distance(SILL) < 0.02, "{p}");
    }

    #[test]
    fn a_centred_door_leaves_the_straight_line_alone() {
        let way = Way::new(OUT, Vec2::new(0.0, -0.7), Vec2::ZERO);
        for k in 0..=20 {
            let p = OUT.lerp(Vec2::ZERO, k as f32 / 20.0);
            assert!(near(way.drawn(p).0, p));
        }
    }

    #[test]
    fn follows_every_facing_over_the_map_edge_and_hides_behind_the_door() {
        for facing in [0, 2, 4, 6] {
            let mut map = GameMap::sandbox_walk();
            let mut hut = Building::new(BuildingKind::Hut { size: 1 }, TribeId::Blue, 0, 0, facing);
            hut.flat = true;
            let id = map.add_building(hut);
            let b = map.building(id).unwrap().clone();
            let mut u = map.spawn(TribeId::Blue, UnitKind::Brave, b.door()).clone();
            u.inside = Some(Inside {
                building: id,
                door: b.door(),
            });
            u.action = Action::Entering { to: b.middle() };
            let mut doorways = Doorways::default();
            let cells = |p: (u16, u16)| Vec2::new(p.0 as f32, p.1 as f32) / 512.0;
            let at = |d: &Doorways, u: &Unit, p| through(&map, d, passing(u), u, p);
            assert_eq!(
                at(&doorways, &u, cells(b.middle())),
                (cells(b.middle()), false),
                "no marker: as before"
            );
            doorways.0.insert(id, SILL);
            let (p, hidden) = at(&doorways, &u, cells(b.door()));
            assert!(near(p, cells(b.door())) && !hidden, "facing {facing}: {p}");
            assert!(at(&doorways, &u, cells(b.middle())).1);
            let sill = to_map(&b, SILL);
            let crossed = (0..=200).any(|k| {
                let line = to_local(&b, cells(b.door())).lerp(Vec2::ZERO, k as f32 / 200.0);
                at(&doorways, &u, to_map(&b, line)).0.distance(sill) < 0.02
            });
            assert!(crossed, "facing {facing}");
            u.inside = None;
            assert_eq!(passing(&u), None);
        }
    }

    #[test]
    fn our_huts_people_go_in_and_out_through_the_door_of_the_model() {
        let cells = |p: (u16, u16)| Vec2::new(p.0 as f32, p.1 as f32) / 512.0;
        for (size, facing) in (1..=3).flat_map(|s| [0, 2, 4, 6].map(|f| (s, f))) {
            let kind = BuildingKind::Hut { size };
            let sill = crate::generated_buildings::doorway(kind).unwrap();
            let mut map = GameMap::sandbox_walk();
            let mut hut = Building::new(kind, TribeId::Blue, 20000, 20000, facing);
            hut.flat = true;
            let id = map.add_building(hut);
            let b = map.building(id).unwrap().clone();
            let mut u = map.spawn(TribeId::Blue, UnitKind::Brave, b.door()).clone();
            u.inside = Some(Inside {
                building: id,
                door: b.door(),
            });
            let doorways = Doorways(HashMap::from([(id, sill)]));
            let (outside, middle) = (cells(b.door()), cells(b.middle()));
            for (action, from, to) in [
                (Action::Entering { to: b.middle() }, outside, middle),
                (Action::Walking { to: b.door() }, middle, outside),
            ] {
                u.action = action;
                let walk: Vec<_> = (0..=400)
                    .map(|k| from.lerp(to, k as f32 / 400.0))
                    .map(|at| through(&map, &doorways, passing(&u), &u, at))
                    .collect();
                let name = format!("size {size}, facing {facing}, {action:?}");
                let door = to_map(&b, sill);
                assert!(walk.iter().any(|(p, _)| p.distance(door) < 0.02), "{name}");
                // Out of sight behind the walls, in sight once out of the door.
                let (first, last) = (walk[0].1, walk[400].1);
                assert_eq!((first, last), (to == outside, to == middle), "{name}");
                for (p, hidden) in &walk {
                    assert!(*hidden || to_local(&b, *p).y < sill.y + 0.2, "{name}: {p}");
                }
            }
        }
    }
}
