//! Helpers shared by the encoder tests.

use std::sync::LazyLock;

use mtg_bots_contract::tensors::ObsRow;
use mtg_bots_contract::view::{DecisionPoint, PublicView};
use mtg_encode::synthetic::{Generator, Sample};
use mtg_encode::{EncodeError, ObservationEncoder, ReferenceEncoder};

static GENERATOR: LazyLock<Generator> = LazyLock::new(Generator::new);

pub fn generator() -> &'static Generator {
    &GENERATOR
}

pub fn encode_view(sample: &Sample, view: &PublicView) -> Result<ObsRow, EncodeError> {
    let mut point: DecisionPoint = sample.point.clone();
    ReferenceEncoder.encode(view, &mut point, sample.deck)
}

pub fn encode_sample(sample: &Sample) -> ObsRow {
    encode_view(sample, &sample.view)
        .unwrap_or_else(|error| panic!("seed {} does not encode: {error}", sample.seed))
}
