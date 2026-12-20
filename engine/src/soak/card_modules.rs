//! Finds the engine enum variants that only say which card module
//! implements a behavior, by reading the engine source. A card module is a
//! file under `src/game` that declares an enum named after the file with a
//! suffix from `MODULE_TYPE_SUFFIXES`, such as `PonzaRule` in
//! `continuous/rules/ponza.rs`. A module variant is a variant `Ponza(PonzaRule)`
//! of another enum, and its wrapper is the variant that holds that enum, such
//! as `Rule(RuleAbility)`. `bots/contract/card_modules.csv` lists the pairs.
//! The `Extended` enums of `effect/extended.rs` fit the same shape, and the
//! feature walk lifts `Extended` under every parent, so they are left out.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use mtg_bots_contract::features::EXTENDED_KEY;
use mtg_bots_contract::modules::ModuleVariant;

const GAME_SOURCE: &str = "src/game";
const RUST_EXTENSION: &str = "rs";
const ENUM_PREFIX: &str = "pub enum ";
const VARIANT_END: &str = "),";
const BOX_PREFIX: &str = "Box<";
const BOX_SUFFIX: &str = ">";
const WORD_SEPARATOR: char = '_';
/// The type suffixes of a module enum, as in `ReanimatorEffect`.
const MODULE_TYPE_SUFFIXES: [&str; 5] = ["Condition", "Effect", "Filter", "Rule", "Value"];

fn rust_files(dir: &Path, found: &mut Vec<PathBuf>) {
    let entries = fs::read_dir(dir).unwrap_or_else(|error| panic!("{}: {error}", dir.display()));
    for entry in entries {
        let path = entry.expect("a directory entry reads").path();
        if path.is_dir() {
            rust_files(&path, found);
        } else if path.extension().is_some_and(|ext| ext == RUST_EXTENSION) {
            found.push(path);
        }
    }
}

/// `living_end` becomes `LivingEnd`.
fn camel_case(stem: &str) -> String {
    stem.split(WORD_SEPARATOR)
        .map(|word| {
            let mut chars = word.chars();
            chars.next().map_or_else(String::new, |first| {
                first.to_uppercase().chain(chars).collect::<String>()
            })
        })
        .collect()
}

fn enum_name(line: &str) -> Option<&str> {
    let rest = line.trim().strip_prefix(ENUM_PREFIX)?;
    let end = rest
        .find(|c: char| !c.is_alphanumeric())
        .unwrap_or(rest.len());
    Some(&rest[..end])
}

/// A one-field tuple variant line, `Name(Type),`, as the name and the type
/// with any `Box` removed.
fn tuple_variant(line: &str) -> Option<(&str, &str)> {
    let (name, field) = line.trim().strip_suffix(VARIANT_END)?.split_once('(')?;
    let field = field
        .strip_prefix(BOX_PREFIX)
        .and_then(|inner| inner.strip_suffix(BOX_SUFFIX))
        .unwrap_or(field);
    let plain = |text: &str| !text.is_empty() && text.chars().all(char::is_alphanumeric);
    (plain(name) && plain(field)).then_some((name, field))
}

struct Source {
    stem: String,
    text: String,
}

fn sources() -> Vec<Source> {
    let mut files = vec![];
    rust_files(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(GAME_SOURCE),
        &mut files,
    );
    files.sort();
    files
        .into_iter()
        .map(|path| Source {
            stem: path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .expect("a source file has a UTF-8 stem")
                .to_owned(),
            text: fs::read_to_string(&path).expect("a source file reads"),
        })
        .collect()
}

/// Every module name with the module enums that carry it.
fn module_types(sources: &[Source]) -> BTreeMap<String, BTreeSet<String>> {
    let mut modules: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for source in sources {
        let module = camel_case(&source.stem);
        if module == EXTENDED_KEY {
            continue;
        }
        for name in source.text.lines().filter_map(enum_name) {
            let is_module_type = name
                .strip_prefix(module.as_str())
                .is_some_and(|suffix| MODULE_TYPE_SUFFIXES.contains(&suffix));
            if is_module_type {
                modules
                    .entry(module.clone())
                    .or_default()
                    .insert(name.to_owned());
            }
        }
    }
    modules
}

/// Every module variant of the engine, with the serialized key of the
/// variant that holds its enum.
pub(crate) fn module_variants() -> Vec<ModuleVariant> {
    let sources = sources();
    let modules = module_types(&sources);
    let mut wrapped: BTreeSet<(String, String)> = BTreeSet::new();
    let mut holders: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for source in &sources {
        let mut current: Option<&str> = None;
        for line in source.text.lines() {
            if let Some(name) = enum_name(line) {
                current = Some(name);
                continue;
            }
            let Some((variant, field)) = tuple_variant(line) else {
                continue;
            };
            holders
                .entry(field.to_owned())
                .or_default()
                .insert(variant.to_owned());
            let is_module = modules
                .get(variant)
                .is_some_and(|types| types.contains(field));
            if let (true, Some(owner)) = (is_module, current) {
                wrapped.insert((owner.to_owned(), variant.to_owned()));
            }
        }
    }
    wrapped
        .into_iter()
        .flat_map(|(owner, module)| {
            let keys = holders
                .get(&owner)
                .unwrap_or_else(|| panic!("no enum variant holds {owner}, which holds {module}"));
            keys.iter()
                .map(|wrapper| ModuleVariant {
                    wrapper: wrapper.clone(),
                    module: module.clone(),
                })
                .collect::<Vec<_>>()
        })
        .collect()
}
