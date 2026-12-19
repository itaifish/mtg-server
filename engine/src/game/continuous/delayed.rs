use serde::{Deserialize, Serialize};

use super::ContinuousEffects;
use crate::game::card::{ObjectId, PlayerId};
use crate::game::effect::Effect;
use crate::game::event::{TriggerEvent, TriggerFilter};
use crate::game::phases_and_steps::Phase;

/// CR 603.7: an ability that an effect made and that triggers once, the
/// next time its event happens.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DelayedTrigger {
    pub id: u64,
    /// CR 603.7d: the source of the spell or ability that made it.
    pub source_id: ObjectId,
    /// CR 603.7e
    pub controller: PlayerId,
    pub trigger: TriggerEvent,
    pub filters: Vec<TriggerFilter>,
    pub effect: Effect,
    pub description: String,
}

/// The abilities that already triggered in the current step and that
/// trigger once for one batch of events, such as "whenever one or more
/// creatures you control deal combat damage".
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(super) struct StepBatches {
    step: Option<(u32, Phase)>,
    /// The source and the index of the ability on it.
    triggered: Vec<(ObjectId, usize)>,
}

impl ContinuousEffects {
    pub fn add_delayed_trigger(
        &mut self,
        source_id: ObjectId,
        controller: impl Into<PlayerId>,
        trigger: TriggerEvent,
        filters: Vec<TriggerFilter>,
        effect: Effect,
        description: impl Into<String>,
    ) -> u64 {
        let id = self.next_delayed_id;
        self.next_delayed_id += 1;
        self.delayed.push(DelayedTrigger {
            id,
            source_id,
            controller: controller.into(),
            trigger,
            filters,
            effect,
            description: description.into(),
        });
        id
    }

    pub fn delayed_triggers(&self) -> &[DelayedTrigger] {
        &self.delayed
    }

    /// CR 603.7b: a delayed triggered ability triggers only once.
    pub fn remove_delayed_triggers(&mut self, ids: &[u64]) {
        self.delayed.retain(|trigger| !ids.contains(&trigger.id));
    }

    pub fn triggered_this_step(
        &self,
        turn: u32,
        phase: Phase,
        source_id: ObjectId,
        ability_index: usize,
    ) -> bool {
        self.step_batches.step == Some((turn, phase))
            && self
                .step_batches
                .triggered
                .contains(&(source_id, ability_index))
    }

    pub fn record_step_triggers(
        &mut self,
        turn: u32,
        phase: Phase,
        triggered: Vec<(ObjectId, usize)>,
    ) {
        if triggered.is_empty() {
            return;
        }
        if self.step_batches.step != Some((turn, phase)) {
            self.step_batches = StepBatches {
                step: Some((turn, phase)),
                triggered: vec![],
            };
        }
        self.step_batches.triggered.extend(triggered);
    }
}
