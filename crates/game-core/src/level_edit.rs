//! The editor's work put back into the level file it was played from (docs/specs/level-format.md "Writing levels"): the
//! ground's heights and the trees as they stand; everything else as the file had it.

use crate::terrain::Heightmap;
use crate::tree::Tree;
use pop3_format::level::{
    GENERAL_TRIGGER, KIND_GENERAL, KIND_SCENERY, Level, MAX_THINGS, Thing, ThingData,
};
use pop3_format::write::NEUTRAL;

/// `level` with `terrain` and `trees` in place of its own. The things stay packed from slot 0 in the file's order, new
/// trees last, and the triggers' targets follow the things they point at (0, none, for a tree that is gone). `Err`
/// with how many things there would be when they do not fit.
pub fn edited(level: &Level, terrain: &Heightmap, trees: &[Tree]) -> Result<Level, usize> {
    let mut left: Vec<&Tree> = trees.iter().filter(|t| t.size > 0).collect();
    let mut things: Vec<Thing> = Vec::new();
    // Each old slot's new one, 1-based as targets are.
    let mut moved = std::collections::BTreeMap::new();
    for thing in &level.things {
        if let Some(kind) = thing.tree_type() {
            let cell = crate::tree::cell_at((thing.x, thing.z));
            let same = |t: &&Tree| t.cell() == cell && t.variant == kind % crate::tree::VARIANTS;
            let Some(k) = left.iter().position(same) else {
                continue;
            };
            left.remove(k);
        }
        moved.insert(thing.slot + 1, things.len() as u16 + 1);
        things.push(thing.clone());
    }
    things.extend(left.into_iter().map(|t| {
        let (x, z) = t.cell();
        Thing::at_cell(KIND_SCENERY, t.variant + 1, NEUTRAL, (x as u8, z as u8)).turned(t.angle)
    }));
    if things.len() > MAX_THINGS {
        return Err(things.len());
    }
    for (slot, thing) in things.iter_mut().enumerate() {
        thing.slot = slot as u16;
        if (thing.kind, thing.model) == (KIND_GENERAL, GENERAL_TRIGGER)
            && let ThingData::Trigger(mut t) = thing.data()
        {
            for target in &mut t.targets {
                *target = moved.get(target).copied().unwrap_or(0);
            }
            thing.set_targets(t.targets);
        }
    }
    Ok(Level {
        heights: terrain.heights().to_vec(),
        things,
        ..level.clone()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use pop3_format::level::{KIND_PERSON, PERSON_SHAMAN, Trigger};

    #[test]
    fn heights_and_trees_are_the_maps_and_the_rest_the_files() {
        let mut level = Level::empty();
        let tree = |x| Thing::at_cell(KIND_SCENERY, 2, NEUTRAL, (x, 5)).turned(300);
        let felled = level.push(tree(3));
        let kept = level.push(tree(4));
        let shaman = level.push(Thing::at_cell(KIND_PERSON, PERSON_SHAMAN, 0, (9, 9)));
        let targets = [felled, kept, shaman, 0, 0, 0, 0, 0, 0, 0];
        let trigger = Trigger {
            targets,
            count: 7,
            ..Trigger::default()
        };
        level.push(Thing::trigger((8, 8), trigger));

        let mut terrain = Heightmap::from_heights(128, level.heights.clone());
        terrain.set(20, 21, 333);
        let mut trees = vec![
            Tree::new((3, 5), 1, 0),
            Tree::new((4, 5), 1, 4).with_angle(300),
            Tree::new((60, 61), 3, 4).with_angle(1024),
        ];
        let now = edited(&level, &terrain, &trees).unwrap();
        assert_eq!(now.heights[21 * 128 + 20], 333);
        let models: Vec<_> = now
            .things
            .iter()
            .map(|t| (t.slot, t.kind, t.model))
            .collect();
        assert_eq!(
            models,
            [
                (0, KIND_SCENERY, 2),
                (1, KIND_PERSON, PERSON_SHAMAN),
                (2, KIND_GENERAL, GENERAL_TRIGGER),
                (3, KIND_SCENERY, 4),
            ]
        );
        assert_eq!(now.things[0].raw, level.things[1].raw, "as in the file");
        let ThingData::Trigger(t) = now.things[2].data() else {
            panic!("the trigger")
        };
        assert_eq!((t.targets, t.count), ([0, 1, 2, 0, 0, 0, 0, 0, 0, 0], 7));
        let planted = &now.things[3];
        assert_eq!(
            (planted.tree_type(), planted.angle()),
            (Some(3), Some(1024))
        );

        trees.extend((0..MAX_THINGS as i32).map(|k| Tree::new((k % 128, 70 + k / 128), 0, 4)));
        assert_eq!(
            edited(&level, &terrain, &trees).unwrap_err(),
            MAX_THINGS + 4
        );
    }

    #[test]
    fn a_level_just_loaded_is_written_back_as_it_was() {
        let dat = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/levels/two-shores/levl3001.dat");
        let level = Level::load(&dat).unwrap();
        let ground = Heightmap::from_heights(128, level.heights.clone());
        let trees = crate::map::GameMap::load_custom(&dat).unwrap().trees;
        let same = edited(&level, &ground, &trees).unwrap();
        assert!(same.to_bytes() == std::fs::read(&dat).unwrap());
    }
}
