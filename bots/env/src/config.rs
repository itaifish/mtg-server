//! The settings of an environment and the constants every run shares.

use mtg_engine::soak::Deck;

/// CR 104.4: the game is a draw once this many turns have been played.
/// Experiment 1 fixes it at 150.
pub const TURN_CAP: u32 = 150;
/// The most search nodes the oracle may visit for one decision point. A
/// point that needs more raises `EnvFault::OracleBudget`; no candidate is
/// dropped to stay inside it.
pub const ORACLE_NODE_BUDGET: u32 = 20_000;
/// The version of the payment macro's rules. A trajectory records it, so a
/// change to the macro changes which decisions reach the policy.
pub const MACRO_VERSION: u32 = 1;
/// Mixed into the game seed to give the policy a separate random stream.
pub const POLICY_STREAM: u64 = 0x9E37_79B9_7F4A_7C15;
/// Mixed into the game seed for the mulligan heuristic's random choices,
/// so they draw from neither the shuffles nor the policy.
pub const MULLIGAN_STREAM: u64 = 0x6D75_6C6C_6967_616E;

#[derive(Debug, Clone, PartialEq)]
pub struct EnvConfig {
    pub turn_cap: u32,
    pub oracle_node_budget: u32,
    pub macro_version: u32,
    /// The lists the observing seat believes the opponent may play, with
    /// their prior weights. The rest of the mass is on an unnamed list.
    pub opponent_prior: Vec<(Deck, f32)>,
}

impl Default for EnvConfig {
    fn default() -> Self {
        Self {
            turn_cap: TURN_CAP,
            oracle_node_budget: ORACLE_NODE_BUDGET,
            macro_version: MACRO_VERSION,
            opponent_prior: vec![],
        }
    }
}
