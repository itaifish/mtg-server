/// Names this build in the `saved_by` column of every game row it saves.
/// `server/build.rs` sets it at compile time: the commit in `GIT_SHA` when
/// the build is given one, otherwise a hash of the server sources.
pub const THIS_BUILD: &str = env!("MTG_BUILD_ID");
