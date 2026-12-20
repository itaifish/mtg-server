//! The environment's acceptance tests. The game counts are small so the
//! suite runs in a debug build; `MTG_ENV_GAMES` raises them for a full run.

mod corpus;
mod leak_test;
mod list_leak_test;
mod oracle_accepted_test;
mod oracle_listed_test;
mod replay_test;
mod setup_test;
mod tally_test;
