//! Checkpoints run in this process on ONNX Runtime, for evaluation and for
//! an actor with no inference service. The sampling and greedy rules are
//! the service's, from `infer::scoring`.

use std::collections::HashMap;

use mtg_bots_contract::collate::collate;
use mtg_bots_contract::episode::CheckpointId;
use mtg_bots_contract::ids::Tables;
use mtg_bots_contract::stamp::Stamp;
use mtg_bots_contract::tensors::ObsRow;
use mtg_bots_contract::view::CandidateIndex;

use crate::infer::loader::CheckpointSource;
use crate::infer::model::Model;
use crate::infer::scoring::score_row;
use crate::policy::{check_count, Act, Policy, PolicyError, RowOutcome, Selection};

pub struct LocalPolicy<S: CheckpointSource> {
    source: S,
    models: HashMap<CheckpointId, Box<dyn Model>>,
}

impl<S: CheckpointSource> LocalPolicy<S> {
    pub fn new(source: S) -> Self {
        Self {
            source,
            models: HashMap::new(),
        }
    }

    fn model(&mut self, checkpoint: &CheckpointId) -> Result<&mut Box<dyn Model>, PolicyError> {
        if !self.models.contains_key(checkpoint) {
            let load = |message: String| PolicyError::Load {
                checkpoint: checkpoint.clone(),
                message,
            };
            let loaded = self
                .source
                .load(checkpoint)
                .map_err(|error| load(error.to_string()))?;
            let tables = Tables::embedded();
            loaded
                .stamp
                .check(tables)
                .and_then(|()| loaded.stamp.serves(&Stamp::local(), tables))
                .map_err(|error| load(error.to_string()))?;
            self.models.insert(checkpoint.clone(), loaded.model);
        }
        Ok(self
            .models
            .get_mut(checkpoint)
            .expect("the model was inserted above"))
    }
}

impl<S: CheckpointSource> Policy for LocalPolicy<S> {
    fn act(
        &mut self,
        checkpoint: &CheckpointId,
        rows: &[ObsRow],
        selection: &Selection,
    ) -> Result<Vec<RowOutcome>, PolicyError> {
        if rows.is_empty() {
            return Ok(vec![]);
        }
        let inputs = collate(rows);
        let model = self.model(checkpoint)?;
        let output = model
            .run(&inputs)
            .map_err(|error| PolicyError::Model(error.to_string()))?;
        output
            .check(&inputs)
            .map_err(|error| PolicyError::Model(error.to_string()))?;
        let outcomes = rows
            .iter()
            .enumerate()
            .map(|(b, row)| {
                let offset = b * inputs.candidates;
                let logits = &output.logits[offset..offset + row.candidates().len()];
                score_row(logits, output.values[b], selection.row(b))
                    .map(|act| Act {
                        action: CandidateIndex(act.action),
                        logp: act.logp,
                        value: act.value,
                    })
                    .map_err(|error| error.to_string())
            })
            .collect();
        check_count(rows.len(), outcomes)
    }
}
