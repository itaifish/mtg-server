mod basics;
mod boros_energy;
mod builders;
mod creatures;
pub(crate) mod lands;
mod lifegain;
mod registry;
mod spells;
mod starter;
pub(crate) mod tokens;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_builders;
#[cfg(test)]
mod tests_completeness;
#[cfg(test)]
mod tests_creatures;
#[cfg(test)]
mod tests_land_mana;
#[cfg(test)]
mod tests_spells;
#[cfg(test)]
mod tests_support;

#[cfg(test)]
pub use registry::all_card_names;
pub use registry::{card_by_name, card_by_oracle_id};
