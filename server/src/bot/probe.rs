use mtg_bots_contract::constants::{cat_slot, CAND_NUM, CAND_REFS, F_CAT, F_NUM, NO_REF};
use mtg_bots_contract::parts::PartId;
use mtg_bots_contract::tensors::{EncodedCandidate, ObsRow, Token};
use mtg_bots_contract::vocab::{CandKind, DecisionKind, Phase, TokenType, Vocabulary};
use mtg_bots_contract::ContractError;
use thiserror::Error;

use super::policy::{PolicyError, SeatPolicy};

/// The draw the policy samples the probe row with.
const PROBE_DRAW: f64 = 0.5;
const PROBE_CANDIDATES: [CandKind; 2] = [CandKind::Keep, CandKind::Mulligan];

#[derive(Debug, Error)]
pub enum ProbeError {
    #[error("the probe row is not a valid row: {0}")]
    Row(#[from] ContractError),
    #[error("the policy failed the probe decision: {0}")]
    Policy(#[from] PolicyError),
    #[error("the policy chose candidate {chosen} of {listed} in the probe decision")]
    Unlisted { chosen: usize, listed: usize },
}

/// A mulligan decision with no cards in it: the global token, and the keep
/// and mulligan candidates.
pub fn probe_row() -> Result<ObsRow, ContractError> {
    let mut cat = [0; F_CAT];
    cat[cat_slot::TOKEN_TYPE] = i32::from(TokenType::Global.code());
    cat[cat_slot::PHASE] = i32::from(Phase::Pregame.code());
    cat[cat_slot::DECISION_KIND] = i32::from(DecisionKind::Mulligan.code());
    cat[cat_slot::LINK] = NO_REF;
    cat[cat_slot::LINK_SECOND] = NO_REF;
    let global = Token {
        cat,
        num: [0.0; F_NUM],
    };
    let candidates = PROBE_CANDIDATES
        .map(|kind| EncodedCandidate {
            kind,
            card: None,
            part: PartId::NONE,
            refs: [None; CAND_REFS],
            num: [0.0; CAND_NUM],
        })
        .to_vec();
    ObsRow::new(vec![global], candidates)
}

/// `policy`, after it chose a candidate of the probe row. A game plays the
/// purposeful bot for each decision the policy fails, and the lobby goes on
/// offering the trained bot. So a policy that fails here is not offered.
pub fn probed<P: SeatPolicy>(policy: P) -> Result<P, ProbeError> {
    let row = probe_row()?;
    let listed = row.candidates().len();
    let chosen = policy.choose(&row, PROBE_DRAW)?;
    if chosen >= listed {
        return Err(ProbeError::Unlisted { chosen, listed });
    }
    Ok(policy)
}
