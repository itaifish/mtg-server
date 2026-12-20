//! `card_modules.csv`: the engine enum variants that only say which engine
//! module implements a card's behavior, such as `Reanimator` in
//! `{"Extended": {"Reanimator": ..}}` or `Ponza` in
//! `{"Rule": {"Ponza": ..}}`. The engine names a module after the preset deck
//! it was written for, so the feature walk lifts these variants away. The
//! engine test `soak::tests_card_features` derives the file from the engine
//! source and fails when it is stale.

use std::sync::OnceLock;

use crate::error::ContractError;
use crate::ids::LINE_END;

const MODULES_CSV: &str = include_str!("../../card_modules.csv");
/// The header of `card_modules.csv`.
pub const HEADER: &str = "wrapper,module";
const FIELD_SEPARATOR: char = ',';

/// One module variant: the serialized key of the variant that holds the
/// module enum (`Extended`, `Rule`), and the module's variant name.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ModuleVariant {
    pub wrapper: String,
    pub module: String,
}

/// The file text for `variants`, sorted.
pub fn render(variants: &[ModuleVariant]) -> String {
    let mut sorted = variants.to_vec();
    sorted.sort();
    sorted.dedup();
    let mut text = HEADER.to_owned();
    text.push(LINE_END);
    for variant in sorted {
        text.push_str(&variant.wrapper);
        text.push(FIELD_SEPARATOR);
        text.push_str(&variant.module);
        text.push(LINE_END);
    }
    text
}

pub fn parse(text: &str) -> Result<Vec<ModuleVariant>, ContractError> {
    let bad = |message: String| ContractError::Csv {
        file: "card_modules.csv",
        message,
    };
    let mut lines = text.lines();
    if lines.next() != Some(HEADER) {
        return Err(bad(format!("the header is not {HEADER}")));
    }
    lines
        .enumerate()
        .map(|(position, line)| {
            let (wrapper, module) = line
                .split_once(FIELD_SEPARATOR)
                .filter(|(wrapper, module)| !wrapper.is_empty() && !module.is_empty())
                .ok_or_else(|| bad(format!("row {position} is not wrapper,module")))?;
            Ok(ModuleVariant {
                wrapper: wrapper.to_owned(),
                module: module.to_owned(),
            })
        })
        .collect()
}

/// The module variants compiled into this crate.
pub fn embedded() -> &'static [ModuleVariant] {
    static VARIANTS: OnceLock<Vec<ModuleVariant>> = OnceLock::new();
    VARIANTS.get_or_init(|| parse(MODULES_CSV).expect("card_modules.csv parses"))
}

/// Whether `key` under the serialized variant `parent` names a module.
pub fn is_module(key: &str, parent: Option<&str>) -> bool {
    parent.is_some_and(|parent| {
        embedded()
            .iter()
            .any(|variant| variant.module == key && variant.wrapper == parent)
    })
}

/// Every module name, under any wrapper.
pub fn names() -> impl Iterator<Item = &'static str> {
    embedded().iter().map(|variant| variant.module.as_str())
}
