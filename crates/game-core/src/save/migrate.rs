//! What an older save needs before today's types can read it (docs/specs/savegame.md "Versions"). Fields are saved by
//! name, so most changes need nothing here: a new field takes its `#[serde(default)]`, a removed one is skipped.
//! A field renamed or whose type or meaning changed, a renamed or removed enum variant: bump `SCHEMA` and add a
//! step to `MIGRATIONS`, which edits the saved tree before it is read.

use ciborium::Value;

/// The saved types' level: one more for each change the names alone cannot absorb.
pub const SCHEMA: u32 = 2;

/// One step, from schema `from` to the next one.
pub struct Migration {
    pub from: u32,
    pub header: fn(&mut Value),
    pub body: fn(&mut Value),
}

/// Every step since schema 1, in order; never removed, or the saves before it no longer load.
pub const MIGRATIONS: &[Migration] = &[Migration {
    from: 1,
    header: unchanged,
    body: end_settling,
}];

/// Schema 1 had people wait on the ground after a tumble (`Action::Settling`), gone since: a tumble on the ground, which
/// ends on their next turn with whatever they had to do.
fn end_settling(body: &mut Value) {
    let Some(units) = at_path(body, &["game", "map", "units"]) else {
        return;
    };
    each(units, |unit| {
        if let Some(action) = field(unit, "action")
            && at_path(action, &["Settling"]).is_some()
        {
            *action = Value::Text("Tumbling".into());
        }
    });
}

/// The part of a save a step edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Header,
    Body,
}

/// `value`, a `part` saved at schema `from`, as the last of `steps` leaves it.
pub fn migrate(value: &mut Value, part: Part, from: u32, steps: &[Migration]) {
    for step in steps.iter().filter(|s| s.from >= from) {
        match part {
            Part::Header => (step.header)(value),
            Part::Body => (step.body)(value),
        }
    }
}

/// The step's side with nothing to change.
pub fn unchanged(_: &mut Value) {}

/// The field `name` of a struct (or of a variant with named fields).
pub fn field<'a>(value: &'a mut Value, name: &str) -> Option<&'a mut Value> {
    value
        .as_map_mut()?
        .iter_mut()
        .find(|(k, _)| k.as_text() == Some(name))
        .map(|(_, v)| v)
}

/// The field at the end of `path`, from `value` down.
pub fn at_path<'a>(value: &'a mut Value, path: &[&str]) -> Option<&'a mut Value> {
    path.iter().try_fold(value, |v, name| field(v, name))
}

/// Rename a struct's field; also a variant that holds something, inside its own value (`{"Variant": ...}`).
pub fn rename_key(value: &mut Value, old: &str, new: &str) {
    for (k, _) in value.as_map_mut().into_iter().flatten() {
        if k.as_text() == Some(old) {
            *k = Value::Text(new.into());
        }
    }
}

/// `edit` on each item of a list.
pub fn each(value: &mut Value, edit: impl FnMut(&mut Value)) {
    value.as_array_mut().into_iter().flatten().for_each(edit);
}

/// `edit` on `value` and everything in it, the innermost first: for a type found in many places.
pub fn everywhere(value: &mut Value, edit: &mut impl FnMut(&mut Value)) {
    match value {
        Value::Array(items) => items.iter_mut().for_each(|v| everywhere(v, edit)),
        Value::Map(entries) => entries.iter_mut().for_each(|(k, v)| {
            everywhere(k, edit);
            everywhere(v, edit);
        }),
        _ => {}
    }
    edit(value);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::{Deserialize, Serialize};

    #[derive(Serialize)]
    struct Old {
        life: u8,
        name: String,
        gone: u32,
        state: OldState,
    }
    #[derive(Serialize)]
    enum OldState {
        Walking { to: u8 },
    }
    #[derive(Deserialize, PartialEq, Debug)]
    struct New {
        name: String,
        /// `life`, in tenths since schema 2.
        health: u32,
        #[serde(default)]
        added: Option<u8>,
        state: NewState,
    }
    #[derive(Deserialize, PartialEq, Debug)]
    enum NewState {
        Moving { to: u8 },
    }

    const STEPS: &[Migration] = &[
        Migration {
            from: 1,
            header: unchanged,
            body: |v| {
                if let Some(units) = at_path(v, &["map", "units"]) {
                    each(units, |u| {
                        rename_key(u, "life", "health");
                        if let Some(h) = field(u, "health")
                            && let Some(n) = h.as_integer()
                        {
                            *h = Value::from(i64::try_from(n).unwrap_or(0) * 10);
                        }
                    });
                }
            },
        },
        Migration {
            from: 2,
            header: unchanged,
            body: |v| everywhere(v, &mut |v| rename_key(v, "Walking", "Moving")),
        },
    ];

    #[derive(Serialize)]
    struct Map<T> {
        units: Vec<T>,
    }
    #[derive(Serialize)]
    struct Body<T> {
        map: Map<T>,
    }

    fn old() -> Value {
        Value::serialized(&Body {
            map: Map {
                units: vec![Old {
                    life: 7,
                    name: "Ana".into(),
                    gone: 3,
                    state: OldState::Walking { to: 4 },
                }],
            },
        })
        .unwrap()
    }

    #[test]
    fn an_old_struct_reads_as_todays_after_its_steps() {
        let mut v = old();
        migrate(&mut v, Part::Body, 1, STEPS);
        let units = at_path(&mut v, &["map", "units"]).unwrap();
        assert_eq!(
            units.deserialized::<Vec<New>>().unwrap(),
            [New {
                name: "Ana".into(),
                health: 70,
                added: None,
                state: NewState::Moving { to: 4 },
            }]
        );
    }

    #[test]
    fn only_the_steps_since_the_save_run_and_on_their_part() {
        let mut v = old();
        migrate(&mut v, Part::Body, 3, STEPS);
        assert_eq!(v, old());
        migrate(&mut v, Part::Header, 1, STEPS);
        assert_eq!(v, old());
        migrate(&mut v, Part::Body, 2, STEPS);
        let unit = &mut at_path(&mut v, &["map", "units"])
            .unwrap()
            .as_array_mut()
            .unwrap()[0];
        assert!(field(unit, "life").is_some());
        assert!(at_path(unit, &["state", "Moving"]).is_some());
    }

    #[test]
    fn someone_settling_after_a_tumble_ends_it() {
        use crate::unit::Action;
        #[derive(Serialize)]
        struct Body<'a> {
            game: &'a crate::save::Snapshot,
        }
        let mut map = crate::map::GameMap::sandbox_units();
        map.units.truncate(2);
        let game = crate::save::Snapshot {
            map,
            schedule: crate::schedule::Schedule::single(
                crate::tribes::TribeId::Blue,
                crate::time::Tick::ZERO,
            ),
        };
        let mut v = Value::serialized(&Body { game: &game }).unwrap();
        let units = at_path(&mut v, &["game", "map", "units"]).unwrap();
        let first = &mut units.as_array_mut().unwrap()[0];
        let left = Value::Map(vec![(Value::Text("left".into()), Value::from(9))]);
        *field(first, "action").unwrap() = Value::Map(vec![(Value::Text("Settling".into()), left)]);
        migrate(&mut v, Part::Body, 1, MIGRATIONS);
        let read: crate::save::Snapshot = field(&mut v, "game").unwrap().deserialized().unwrap();
        assert_eq!(read.map.units[0].action, Action::Tumbling);
        assert_eq!(read.map.units[1].action, game.map.units[1].action);
    }

    #[test]
    fn there_is_one_step_per_schema() {
        let from: Vec<u32> = MIGRATIONS.iter().map(|m| m.from).collect();
        assert_eq!(from, (1..SCHEMA).collect::<Vec<_>>());
    }
}
