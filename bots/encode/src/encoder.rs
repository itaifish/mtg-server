//! Turns what the environment shows one seat into the observation row the
//! policy reads.

use mtg_bots_contract::encode::{canonicalize, encode};
use mtg_bots_contract::ids::DeckId;
use mtg_bots_contract::tensors::ObsRow;
use mtg_bots_contract::view::{DecisionPoint, PublicView};
use mtg_bots_contract::vocab::DecisionKind;

use crate::error::EncodeError;

/// Encodes one decision for the acting seat. An implementation sorts
/// `point` into canonical order in place, so the index the policy returns
/// names the same candidate in `point`.
pub trait ObservationEncoder {
    fn encode(
        &self,
        view: &PublicView,
        point: &mut DecisionPoint,
        deck: DeckId,
    ) -> Result<ObsRow, EncodeError>;
}

/// The encoding `bots/contract/encoder.md` defines, through the reference
/// encoder in `mtg-bots-contract`.
#[derive(Debug, Clone, Copy, Default)]
pub struct ReferenceEncoder;

impl ObservationEncoder for ReferenceEncoder {
    fn encode(
        &self,
        view: &PublicView,
        point: &mut DecisionPoint,
        deck: DeckId,
    ) -> Result<ObsRow, EncodeError> {
        canonicalize(view, point)?;
        Ok(encode(view, point, deck)?)
    }
}

/// One encoded decision, with the trajectory facts that come from the same
/// view and point, so a writer cannot pair a row with another decision's
/// turn or kind.
#[derive(Debug, Clone, PartialEq)]
pub struct EncodedDecision {
    game_step: u32,
    turn: u16,
    kind: DecisionKind,
    row: ObsRow,
}

impl EncodedDecision {
    /// `game_step` is the decision's position among every decision of the
    /// game, both seats and forced decisions included.
    pub fn new<E: ObservationEncoder>(
        encoder: &E,
        view: &PublicView,
        point: &mut DecisionPoint,
        deck: DeckId,
        game_step: u32,
    ) -> Result<Self, EncodeError> {
        let row = encoder.encode(view, point, deck)?;
        Ok(Self {
            game_step,
            turn: view.turn,
            kind: point.kind,
            row,
        })
    }

    pub fn game_step(&self) -> u32 {
        self.game_step
    }

    pub fn turn(&self) -> u16 {
        self.turn
    }

    pub fn kind(&self) -> DecisionKind {
        self.kind
    }

    pub fn row(&self) -> &ObsRow {
        &self.row
    }

    pub fn into_row(self) -> ObsRow {
        self.row
    }
}
