//! The scenarios compiled into this crate from `bots/bot/scenarios`: one
//! line scenario for each `.scenario` file, and the recipes of
//! `recipes.txt`.

use std::sync::Arc;

use thiserror::Error;

use crate::scenario::recipe::{self, Recipes};
use crate::scenario::text::{parse, TextError};
use crate::scenario::Scenario;

include!(concat!(env!("OUT_DIR"), "/scenarios.rs"));

const RECIPE_FILE: &str = "recipes.txt";

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{file}: {source}")]
pub struct SetError {
    pub file: &'static str,
    #[source]
    pub source: TextError,
}

/// Every committed line scenario, in file name order.
pub fn lines() -> Result<Vec<Arc<Scenario>>, SetError> {
    FILES
        .iter()
        .map(|(file, text)| {
            parse(file, text)
                .map(Arc::new)
                .map_err(|source| SetError { file, source })
        })
        .collect()
}

/// Every committed recipe and opening, in file order.
pub fn recipes() -> Result<Recipes, SetError> {
    recipe::parse(RECIPES).map_err(|source| SetError {
        file: RECIPE_FILE,
        source,
    })
}
