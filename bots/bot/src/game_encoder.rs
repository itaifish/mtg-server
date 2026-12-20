//! The observation encoder a game encodes its network and behavior-cloning
//! decisions with. Games use the reference encoder of `mtg-encode`, and a
//! test passes another one to make a decision fail.

use std::fmt;
use std::sync::Arc;

use mtg_bots_contract::tensors::ObsRow;
use mtg_bots_contract::view::{DecisionPoint, PublicView};
use mtg_encode::{EncodeError, ObservationEncoder, ReferenceEncoder};

#[derive(Clone)]
pub struct GameEncoder(Arc<dyn ObservationEncoder + Send + Sync>);

impl GameEncoder {
    pub fn new(encoder: impl ObservationEncoder + Send + Sync + 'static) -> Self {
        Self(Arc::new(encoder))
    }
}

impl Default for GameEncoder {
    fn default() -> Self {
        Self::new(ReferenceEncoder)
    }
}

impl ObservationEncoder for GameEncoder {
    fn encode(&self, view: &PublicView, point: &mut DecisionPoint) -> Result<ObsRow, EncodeError> {
        self.0.encode(view, point)
    }
}

impl fmt::Debug for GameEncoder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("GameEncoder")
    }
}
