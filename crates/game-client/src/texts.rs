//! Our own interface's texts (docs/specs/language.md "Our own texts"): `assets/lang/<code>.ftl`, and the Encyclopaedia's in
//! `assets/lang/encyclopaedia`, Fluent files built into the game. `t` gives a text by its key in the language in use, in English when that language lacks it.
//!
//! The language in use is kept here for the whole program, next to `PlayerLanguage`: the functions that word things are
//! pure and called from everywhere, and only what is on screen depends on it.

use crate::language::Language;
use bevy::log::error;
use bevy::prelude::*;
use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentResource, FluentValue};
use std::collections::HashMap;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicU8, Ordering};

/// The languages our interface is written in; the others read in English.
const FILES: [(Language, &str); 3] = [
    (
        Language::English,
        concat!(
            include_str!("../../../assets/lang/en.ftl"),
            "\n",
            include_str!("../../../assets/lang/encyclopaedia/en.ftl")
        ),
    ),
    (
        Language::French,
        concat!(
            include_str!("../../../assets/lang/fr.ftl"),
            "\n",
            include_str!("../../../assets/lang/encyclopaedia/fr.ftl")
        ),
    ),
    (
        Language::German,
        concat!(
            include_str!("../../../assets/lang/de.ftl"),
            "\n",
            include_str!("../../../assets/lang/encyclopaedia/de.ftl")
        ),
    ),
];

/// A language's texts.
struct Table {
    /// Those that take no variable, ready.
    plain: HashMap<String, String>,
    bundle: FluentBundle<FluentResource>,
}

static TABLES: LazyLock<Vec<(Language, Table)>> = LazyLock::new(|| {
    FILES
        .iter()
        .map(|&(language, source)| (language, Table::read(language, source)))
        .collect()
});

/// Whether our interface is written in `language`.
pub fn written_in(language: Language) -> bool {
    FILES.iter().any(|(l, _)| *l == language)
}

/// `Language::number` of the one in use.
static NOW: AtomicU8 = AtomicU8::new(0);

/// `language` is the one in use from now on.
pub fn set_language(language: Language) {
    NOW.store(language.number(), Ordering::Relaxed);
}

impl Table {
    fn read(language: Language, source: &str) -> Self {
        let (texts, wrong) = crate::level_texts::parse(source);
        // A text with a variable cannot be made without it: told as wrong there, left to `with`.
        let needs = |key: &str| wrong.iter().any(|w| w.starts_with(&format!("{key}: ")));
        let plain = texts.into_iter().filter(|(key, _)| !needs(key)).collect();
        let resource = FluentResource::try_new(source.to_string()).unwrap_or_else(|(some, _)| some);
        let id = language.code().parse().unwrap_or_default();
        let mut bundle = FluentBundle::new_concurrent(vec![id]);
        bundle.set_use_isolating(false);
        if let Err(errors) = bundle.add_resource(resource) {
            error!("{} texts: {errors:?}", language.code());
        }
        Table { plain, bundle }
    }

    fn with(&self, key: &str, args: &FluentArgs) -> Option<String> {
        let pattern = self.bundle.get_message(key)?.value()?;
        let mut errors = Vec::new();
        let text = self.bundle.format_pattern(pattern, Some(args), &mut errors);
        for e in errors {
            error!("text {key}: {e}");
        }
        Some(text.into_owned())
    }
}

/// The tables to look in: the language in use, then English.
fn tables() -> impl Iterator<Item = &'static Table> {
    let now = NOW.load(Ordering::Relaxed);
    [now, Language::English.number()]
        .into_iter()
        .filter_map(|n| TABLES.iter().find(|(l, _)| l.number() == n).map(|t| &t.1))
}

/// The text `key`; the key itself for one there is not (a test looks for them).
pub fn t(key: &'static str) -> &'static str {
    find(key).unwrap_or(key)
}

/// The text `key`, if there is one.
pub fn find(key: &str) -> Option<&'static str> {
    tables().find_map(|t| t.plain.get(key).map(String::as_str))
}

#[cfg(test)]
pub fn find_in(language: Language, key: &str) -> Option<&'static str> {
    let table = &TABLES.iter().find(|(l, _)| *l == language)?.1;
    table.plain.get(key).map(String::as_str)
}

/// The text `key` with its variables filled.
pub fn t_with<const N: usize>(key: &'static str, args: [(&'static str, FluentValue); N]) -> String {
    let args = args.into_iter().collect::<FluentArgs>();
    tables()
        .find_map(|t| t.with(key, &args))
        .unwrap_or_else(|| key.to_string())
}

/// What `game-core` calls something ("Drum tower", "Hut 2"), in the language in use: the text `name-drum-tower`, a number at the
/// end kept; its own word for one without a text.
pub fn t_name(name: &str) -> String {
    let (word, number) = match name.rsplit_once(' ') {
        Some((word, n)) if n.bytes().all(|b| b.is_ascii_digit()) => (word, Some(n)),
        _ => (name, None),
    };
    let text = find(&name_key(word)).unwrap_or(word);
    number.map_or_else(|| text.to_string(), |n| format!("{text} {n}"))
}

fn name_key(name: &str) -> String {
    format!("name-{}", name.to_lowercase().replace(' ', "-"))
}

/// On a text written once: which one, to write it again when the language changes.
#[derive(Component, Clone, Copy)]
pub struct Translated(pub &'static str);

/// A `Text` that follows the language.
pub fn translated(key: &'static str) -> (Text, Translated) {
    (Text::new(t(key)), Translated(key))
}

/// After `set_language`.
pub fn write_again(mut texts: Query<(&mut Text, &Translated)>) {
    for (mut text, key) in &mut texts {
        text.0 = t(key.0).to_string();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fluent_syntax::ast::{Entry, Expression, InlineExpression, PatternElement};
    use std::collections::{BTreeMap, BTreeSet};

    /// A file's keys, each with the variables its text takes.
    fn keys(source: &str) -> BTreeMap<String, BTreeSet<String>> {
        let ast = fluent_syntax::parser::parse(source).expect("reads whole");
        let message = |e: &Entry<&str>| match e {
            Entry::Message(m) => {
                let mut taken = BTreeSet::new();
                let pattern = m.value.as_ref().expect("a text");
                for e in &pattern.elements {
                    if let PatternElement::Placeable { expression } = e {
                        let (Expression::Inline(i) | Expression::Select { selector: i, .. }) =
                            expression;
                        if let InlineExpression::VariableReference { id } = i {
                            taken.insert(id.name.to_string());
                        }
                    }
                }
                Some((m.id.name.to_string(), taken))
            }
            Entry::Comment(_) | Entry::GroupComment(_) | Entry::ResourceComment(_) => None,
            other => panic!("{other:?}"),
        };
        ast.body.iter().filter_map(message).collect()
    }

    fn sources(dir: &std::path::Path, out: &mut String) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let path = e.path();
            if path.is_dir() {
                sources(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") && !path.ends_with("texts.rs") {
                out.push_str(&std::fs::read_to_string(path).unwrap());
            }
        }
    }

    #[test]
    fn every_language_has_every_text_with_the_same_variables() {
        let english = keys(FILES[0].1);
        for (language, source) in &FILES[1..] {
            let theirs = keys(source);
            for (key, taken) in &english {
                assert_eq!(theirs.get(key), Some(taken), "{language:?} {key}");
            }
            let extra: Vec<_> = theirs
                .keys()
                .filter(|k| !english.contains_key(*k))
                .collect();
            assert!(extra.is_empty(), "{language:?}: not in English: {extra:?}");
        }
    }

    #[test]
    fn the_code_and_the_file_have_the_same_keys() {
        let mut code = String::new();
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        sources(&src, &mut code);
        let english = keys(FILES[0].1);
        let by_word = |k: &String| k.starts_with("name-") || k.starts_with("topic-");
        for key in english.keys().filter(|k| !by_word(k)) {
            assert!(
                code.contains(&format!("\"{key}\"")),
                "never asked for: {key}"
            );
        }
        let asked = |call: &'static str| {
            code.split(call)
                .skip(1)
                .filter_map(|rest| rest.trim_start().strip_prefix('"')?.split('"').next())
        };
        for call in [" t(", "(t(", "&t(", "[t(", "!t(", "translated(", "t_with("] {
            for key in asked(call).filter(|k| !k.contains('{')) {
                assert!(english.contains_key(key), "{call}{key}: not in en.ftl");
                let variables = !english[key].is_empty();
                assert_eq!(call == "t_with(", variables, "{call}{key}: variables");
            }
        }
    }

    #[test]
    fn the_engine_s_names_are_translated_by_their_word() {
        // Every word the engine has for a kind or a doing: what its `name` functions give.
        let core = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../game-core/src");
        let english = keys(FILES[0].1);
        for file in ["unit", "building", "spell_book", "vehicle", "totem"] {
            let source = std::fs::read_to_string(core.join(file).with_extension("rs")).unwrap();
            let mut names = 0;
            for body in source.split("pub fn name(").skip(1) {
                let body = body.split("\n    }\n").next().unwrap();
                let words = body.split('"').skip(1).step_by(2);
                for word in words.map(|w| w.split(" {").next().unwrap()) {
                    assert!(english.contains_key(&name_key(word)), "{file}: {word}");
                    assert_eq!(t_name(word), word, "English is the engine's own word");
                    names += 1;
                }
            }
            assert!(names > 1, "{file}");
        }
        assert_eq!(t_name("Hut 2"), "Hut 2");
        assert_eq!(t_name("No such thing"), "No such thing");
    }

    /// Our panel's room for what the shaman does, beside her picture: longer runs under the tabs.
    #[test]
    fn what_the_shaman_does_fits_beside_her_picture() {
        const ROOM: usize = 24;
        let en = include_str!("../../../assets/lang/en.ftl");
        let doing = en.split_once("## What someone is doing").unwrap().1;
        let keys = doing.lines().filter_map(|l| l.split_once(" = "));
        let keys: Vec<&str> = keys.map(|(k, _)| k).collect();
        for (language, table) in TABLES.iter() {
            let shaman = &table.plain["name-shaman"];
            for k in keys.iter().filter(|k| k.starts_with("name-")) {
                let line = format!("{shaman} ({})", table.plain[*k]);
                assert!(line.chars().count() <= ROOM, "{language:?}: {line}");
            }
        }
    }

    #[test]
    fn a_text_fills_its_variables() {
        assert_eq!(t_with("speed", [("n", 4.into())]), "Speed x4");
        let french = &TABLES
            .iter()
            .find(|(l, _)| *l == Language::French)
            .unwrap()
            .1;
        let args = [("n", FluentValue::from(4))].into_iter().collect();
        assert_eq!(french.with("speed", &args).as_deref(), Some("Vitesse x4"));
        assert_eq!(french.plain["yes"], "Oui");
        assert!(!french.plain.contains_key("speed"));
    }
}
