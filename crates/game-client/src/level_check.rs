//! The rules every level committed in `assets/levels` keeps (docs/specs/level-format.md "Making a level"), checked
//! over the files themselves.

use crate::level_texts::{BRIEFING, ENGLISH, NAME, OBJECTIVE, message_key, parse};
use pop3_ai_script::ast::{Block, Call, Script, Stmt};
use pop3_ai_script::field::Field;
use pop3_ai_script::token::Arg;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The commands whose first argument is a message's number.
const MESSAGE_COMMANDS: [&str; 5] = [
    "CREATE_MSG_NARRATIVE",
    "CREATE_MSG_OBJECTIVE",
    "CREATE_MSG_INFORMATION",
    "CREATE_MSG_INFORMATION_ZOOM",
    "OPEN_DIALOG",
];

/// Every message number a script can show, and whether one is computed (its number then cannot be checked).
fn messages(script: &Script) -> (BTreeSet<i32>, bool) {
    fn walk(block: &Block, call: &mut impl FnMut(&Call)) {
        for stmt in &block.0 {
            match stmt {
                Stmt::Do(c) => call(c),
                Stmt::Every { block, .. } => walk(block, call),
                Stmt::If { then_, else_, .. } => {
                    walk(then_, call);
                    if let Some(block) = else_ {
                        walk(block, call);
                    }
                }
                Stmt::Assign { .. } | Stmt::AssignBinary { .. } | Stmt::Flyby(_) => {}
            }
        }
    }
    let (mut numbers, mut computed) = (BTreeSet::new(), false);
    walk(&script.block, &mut |c| {
        if !MESSAGE_COMMANDS.contains(&c.id.name()) {
            return;
        }
        match c.args.first() {
            Some(Arg::Field(Field::Const(n))) => {
                numbers.insert(*n);
            }
            _ => computed = true,
        }
    });
    (numbers, computed)
}

fn files(folder: &Path, starts: &str, ends: &str) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let name = p.file_name().unwrap_or_default().to_string_lossy();
            name.starts_with(starts) && name.ends_with(ends)
        })
        .collect();
    found.sort();
    found
}

/// What is wrong with the level in `folder`.
fn faults(folder: &Path, credits: &str) -> Vec<String> {
    let mut wrong = Vec::new();
    let name = folder.file_name().unwrap_or_default().to_string_lossy();
    if !credits.contains(&format!("`levels/{name}/")) {
        wrong.push("no line in assets/CREDITS.md".to_string());
    }
    match &files(folder, "levl", ".dat")[..] {
        [dat] => {
            if let Err(e) = game_core::map::GameMap::load_custom(dat) {
                wrong.push(format!("the level does not load: {e}"));
            }
            if let Err(e) = pop3_format::LevelHeader::load(dat.with_extension("hdr")) {
                wrong.push(format!("the header does not load: {e}"));
            }
        }
        dats => wrong.push(format!("{} levels, not one", dats.len())),
    }
    let mut texts: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for file in files(&folder.join("lang"), "", ".ftl") {
        let language = file.file_stem().unwrap_or_default().to_string_lossy();
        let (read, errors) = parse(&std::fs::read_to_string(&file).unwrap_or_default());
        wrong.extend(errors.iter().map(|e| format!("{language}: {e}")));
        texts.insert(language.into_owned(), read);
    }
    let english = texts.remove(ENGLISH).unwrap_or_default();
    let mut needed = vec![
        NAME.to_string(),
        OBJECTIVE.to_string(),
        BRIEFING.to_string(),
    ];
    for file in files(folder, "cpscr", ".dat") {
        let script = std::fs::read(&file)
            .map_err(|e| e.to_string())
            .and_then(|d| pop3_ai_script::raw::RawScript::parse(&d).map_err(|e| e.to_string()))
            .and_then(|raw| pop3_ai_script::ast::parse(&raw).map_err(|e| e.to_string()));
        match script {
            Ok(script) => {
                let (numbers, computed) = messages(&script);
                needed.extend(numbers.iter().map(|&n| message_key(n.max(0) as u32)));
                if computed {
                    wrong.push(format!(
                        "{}: a message's number is computed",
                        file.display()
                    ));
                }
            }
            Err(e) => wrong.push(format!("{}: {e}", file.display())),
        }
    }
    for key in needed {
        if english.get(&key).is_none_or(|t| t.trim().is_empty()) {
            wrong.push(format!("no `{key}` in English"));
        }
    }
    for (language, keys) in &texts {
        for key in keys.keys().filter(|k| !english.contains_key(*k)) {
            wrong.push(format!("{language}: `{key}` is not in English"));
        }
    }
    wrong
}

#[test]
fn every_committed_level_is_complete() {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let credits = std::fs::read_to_string(assets.join("CREDITS.md")).unwrap();
    let mut folders: Vec<PathBuf> = std::fs::read_dir(assets.join("levels"))
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    folders.sort();
    assert!(!folders.is_empty());
    let order = std::fs::read_to_string(assets.join("levels").join(crate::world::CAMPAIGN));
    for name in crate::world::campaign_order(&order.unwrap()) {
        assert!(
            folders.contains(&assets.join("levels").join(&name)),
            "campaign.txt: no level `{name}`"
        );
    }
    for folder in folders {
        let wrong = faults(&folder, &credits);
        assert!(wrong.is_empty(), "{}: {wrong:#?}", folder.display());
    }
}

#[test]
fn an_empty_folder_has_every_fault() {
    let dir = std::env::temp_dir().join(format!("pop3-check-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("lang")).unwrap();
    std::fs::write(dir.join("lang/en.ftl"), "name = Bay\n").unwrap();
    std::fs::write(dir.join("lang/fr.ftl"), "message-1 = Ici\n").unwrap();
    assert_eq!(
        faults(&dir, ""),
        [
            "no line in assets/CREDITS.md",
            "0 levels, not one",
            "no `objective` in English",
            "no `briefing` in English",
            "fr: `message-1` is not in English",
        ]
    );
}

#[test]
fn a_script_s_messages_are_found_inside_its_blocks() {
    let id = |name: &str| {
        (0..u16::MAX)
            .filter_map(pop3_ai_script::token::CommandId::from_word)
            .find(|c| c.name() == name)
            .unwrap()
    };
    let show = |name: &str, n: Field| {
        Stmt::Do(Call {
            id: id(name),
            args: vec![Arg::Field(n)],
        })
    };
    let script = |inner: Vec<Stmt>| Script {
        version: 12,
        block: Block(vec![
            show("OPEN_DIALOG", Field::Const(4)),
            Stmt::Every {
                period: 16,
                offset: None,
                block: Block(inner),
            },
        ]),
    };
    let told = script(vec![show("CREATE_MSG_OBJECTIVE", Field::Const(2))]);
    assert_eq!(messages(&told), (BTreeSet::from([2, 4]), false));
    let variable = Field::UserVar(pop3_ai_script::field::UserVar(0));
    let computed = script(vec![show("CREATE_MSG_OBJECTIVE", variable)]);
    assert!(messages(&computed).1);
}
