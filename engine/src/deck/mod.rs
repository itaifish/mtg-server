pub mod bot_list;
pub mod format;
pub mod loader;
pub mod modern_banned;
pub mod validation;

#[cfg(test)]
pub(crate) mod tests_bot_list;
#[cfg(test)]
mod tests_modern_banned;
#[cfg(test)]
mod tests_validation;
