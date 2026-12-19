use std::{iter, slice};

use crate::engine::actions::legality::check_targets_from;
use crate::game::card::ObjectId;
use crate::game::effect::extended::ExtendedAnswer;
use crate::game::effect::{target_requirements, TargetKind, ANY_TARGET};
use crate::game::stack::SpellTarget;
use crate::game::state::{
    AnswerContinuation, DecisionAnswer, DecisionKind, GameState, PendingDecision,
};

use super::super::decisions::{breaks_unstated_rule, submit};
use super::subject::of_target;
use super::targets::every_target;
use super::trial::Scratch;
use super::{Disagreement, Mismatch, Tally};

const CHOOSING: &str = "choosing for";
const ACCEPTED: &str = "accepted";
const ALLOWED_BY_THE_TARGET_RULES: &str = "allowed by the target rules";
const REFUSED_BY_THE_TARGET_RULES: &str = "refused by the target rules";

/// The target rules of a decision that chooses targets: the source whose
/// protection and hexproof apply, and the kinds of each slot of the answer.
struct Slots {
    source_id: ObjectId,
    kinds: Vec<Vec<TargetKind>>,
    /// CR 707.10c: a copy can keep the target of the spell it copies, even
    /// one that became illegal.
    kept: Option<SpellTarget>,
    /// One answer names one target for each slot. Otherwise every chosen
    /// target fills the one slot.
    one_per_slot: bool,
}

/// The target rules of the decisions whose answers are targets. `None` for
/// a decision whose choices follow no target rule, such as a discard.
fn slots(state: &GameState, decision: &PendingDecision) -> Option<Slots> {
    match &decision.continuation.answer {
        // CR 603.3d
        AnswerContinuation::TriggerTargets { trigger_index } => {
            let trigger = state.pending_triggers.get(*trigger_index)?;
            Some(Slots {
                source_id: trigger.source_id,
                kinds: target_requirements(&trigger.effect),
                kept: None,
                one_per_slot: true,
            })
        }
        // CR 707.10c
        AnswerContinuation::Extended(ExtendedAnswer::CopyTargets { copy_id }) => {
            let effect = state
                .objects
                .get(copy_id)?
                .definition
                .spell_effect
                .as_ref()?;
            let kept = state.stack.entry(*copy_id)?.targets.first().cloned();
            Some(Slots {
                source_id: *copy_id,
                kinds: target_requirements(effect),
                kept,
                one_per_slot: true,
            })
        }
        // CR 601.2d: the targets of divided damage.
        AnswerContinuation::Extended(ExtendedAnswer::DividedDamage { .. }) => Some(Slots {
            source_id: decision.continuation.context.source_id,
            kinds: vec![ANY_TARGET.to_vec()],
            kept: None,
            one_per_slot: false,
        }),
        _ => None,
    }
}

impl Slots {
    fn allows(&self, state: &GameState, player: &str, slot: usize, target: &SpellTarget) -> bool {
        if self.kept.as_ref() == Some(target) {
            return true;
        }
        let Some(kinds) = self.kinds.get(slot) else {
            return false;
        };
        check_targets_from(
            state,
            player,
            Some(self.source_id),
            slice::from_ref(kinds),
            slice::from_ref(target),
        )
        .is_ok()
    }

    fn allows_anywhere(&self, state: &GameState, player: &str, target: &SpellTarget) -> bool {
        (0..self.kinds.len()).any(|slot| self.allows(state, player, slot, target))
    }
}

/// A choice of players or objects that waits for an answer.
struct Choice<'a> {
    state: &'a GameState,
    decision: &'a PendingDecision,
    min: usize,
    max: usize,
    legal: &'a [SpellTarget],
    allow_repeats: bool,
    slots: Option<Slots>,
}

impl Choice<'_> {
    fn player(&self) -> &str {
        &self.decision.player_id
    }

    /// The answer that names `target` in one of the first `count` slots,
    /// and fills the other slots with the first listed choices that the
    /// slot allows. CR 115.3: a choice that does not allow repeats fills
    /// each slot with a different choice where one is listed.
    fn slotted_answer(
        &self,
        slots: &Slots,
        target: &SpellTarget,
        count: usize,
    ) -> Vec<SpellTarget> {
        let player = self.player();
        let slot = (0..count)
            .find(|slot| slots.allows(self.state, player, *slot, target))
            .unwrap_or_default();
        let mut answer: Vec<SpellTarget> = vec![];
        for other in 0..count {
            if other == slot {
                answer.push(target.clone());
                continue;
            }
            let is_free = |listed: &&SpellTarget| {
                self.allow_repeats || (*listed != target && !answer.contains(listed))
            };
            let filler = self
                .legal
                .iter()
                .filter(is_free)
                .find(|listed| slots.allows(self.state, player, other, listed))
                .or_else(|| self.legal.iter().find(is_free))
                .or_else(|| self.legal.first())
                .cloned()
                .unwrap_or_else(|| target.clone());
            answer.push(filler);
        }
        answer
    }

    /// CR 601.2c, 603.3d: an "up to N targets" choice can name fewer
    /// targets, down to its minimum. Each answer names `target`, the
    /// largest first.
    fn slotted_answers(&self, slots: &Slots, target: &SpellTarget) -> Vec<DecisionAnswer> {
        let all = slots.kinds.len();
        let fewest = if self.allow_repeats {
            all
        } else {
            self.min.clamp(1, all.max(1))
        };
        (fewest..=all)
            .rev()
            .map(|count| DecisionAnswer::Objects(self.slotted_answer(slots, target, count)))
            .collect()
    }

    /// The answer that names `target` and the first other listed choices,
    /// `count` choices in all. A choice that allows repeats, such as a
    /// division of damage, gives `target` every one of them.
    fn padded_answer(&self, target: &SpellTarget, count: usize) -> Vec<SpellTarget> {
        if self.allow_repeats {
            return vec![target.clone(); count];
        }
        let others = self.legal.iter().filter(|other| *other != target).cloned();
        iter::once(target.clone())
            .chain(others)
            .take(count)
            .collect()
    }

    /// CR 702.19b: the other listed choices first and `target` last, so a
    /// division of trample damage reaches the player after the blockers.
    fn last_answer(&self, target: &SpellTarget, count: usize) -> Vec<SpellTarget> {
        let others: Vec<SpellTarget> = self
            .legal
            .iter()
            .filter(|other| *other != target)
            .cloned()
            .collect();
        others
            .iter()
            .cycle()
            .take(count.saturating_sub(1))
            .cloned()
            .chain(iter::once(target.clone()))
            .collect()
    }

    /// The answers that name `target`: the smallest one, and for a choice
    /// whose choices must add up to something, such as a total mana value,
    /// the largest one.
    fn answers(&self, target: &SpellTarget) -> Vec<DecisionAnswer> {
        if let Some(slots) = self.slots.as_ref().filter(|slots| slots.one_per_slot) {
            return self.slotted_answers(slots, target);
        }
        let smallest = self.min.max(1).min(self.max);
        let largest = self.max.min(self.legal.len().max(smallest));
        let mut counts = vec![smallest];
        if largest > smallest {
            counts.push(largest);
        }
        let mut answers: Vec<Vec<SpellTarget>> = counts
            .iter()
            .map(|count| self.padded_answer(target, *count))
            .collect();
        if self.allow_repeats {
            answers.extend(counts.iter().map(|count| self.last_answer(target, *count)));
        }
        answers.into_iter().map(DecisionAnswer::Objects).collect()
    }

    fn disagreement(&self, mismatch: Mismatch, target: &SpellTarget, answer: &str) -> Disagreement {
        Disagreement {
            mismatch,
            action: format!("{CHOOSING} \"{}\"", self.decision.prompt),
            subject: of_target(self.state, self.player(), target),
            answer: answer.to_string(),
        }
    }

    fn check_listed(&self, tally: &mut Tally) -> Vec<Disagreement> {
        let mut found = vec![];
        for target in self.legal {
            tally.listed_choices += 1;
            let mut refusal = None;
            for answer in self.answers(target) {
                match submit(&mut self.state.clone(), self.decision, answer) {
                    Ok(()) => {
                        refusal = None;
                        break;
                    }
                    Err(error) => refusal = Some(error),
                }
            }
            if let Some(error) = refusal {
                if breaks_unstated_rule(&error) {
                    tally.unsettled_choices += 1;
                    continue;
                }
                found.push(self.disagreement(
                    Mismatch::ListedChoiceRefused,
                    target,
                    &error.to_string(),
                ));
                continue;
            }
            let illegal = self
                .slots
                .as_ref()
                .is_some_and(|slots| !slots.allows_anywhere(self.state, self.player(), target));
            if illegal {
                found.push(self.disagreement(
                    Mismatch::ListedChoiceRefused,
                    target,
                    REFUSED_BY_THE_TARGET_RULES,
                ));
            }
        }
        found
    }

    /// The engine checks the answer before it changes the game, so a copy
    /// that refused one is tried again.
    fn check_unlisted(&self, tally: &mut Tally) -> Vec<Disagreement> {
        let mut found = vec![];
        let mut scratch = Scratch::new(self.state);
        let unlisted: Vec<SpellTarget> = every_target(self.state)
            .into_iter()
            .filter(|target| !self.legal.contains(target))
            .collect();
        for target in &unlisted {
            tally.unlisted_choices += 1;
            let accepted = self
                .answers(target)
                .into_iter()
                .any(|answer| submit(scratch.game(), self.decision, answer).is_ok());
            if accepted {
                scratch.throw_away();
                found.push(self.disagreement(Mismatch::UnlistedChoiceAccepted, target, ACCEPTED));
                continue;
            }
            let allowed = self
                .slots
                .as_ref()
                .is_some_and(|slots| slots.allows_anywhere(self.state, self.player(), target));
            if allowed {
                found.push(self.disagreement(
                    Mismatch::UnlistedChoiceLegal,
                    target,
                    ALLOWED_BY_THE_TARGET_RULES,
                ));
            }
        }
        found
    }
}

/// Each listed choice of the pending decision is accepted, and every other
/// player and object is refused. A decision that chooses targets also has
/// each listed choice allowed by the target rules, and each other player
/// and object refused by them.
pub(super) fn check(
    state: &GameState,
    decision: &PendingDecision,
    tally: &mut Tally,
) -> Vec<Disagreement> {
    let DecisionKind::ChooseObjects {
        min,
        max,
        legal,
        allow_repeats,
        ..
    } = &decision.kind
    else {
        return vec![];
    };
    let to_usize = |count: u32| usize::try_from(count).unwrap_or(usize::MAX);
    if *max == 0 {
        return vec![];
    }
    let choice = Choice {
        state,
        decision,
        min: to_usize(*min),
        max: to_usize(*max),
        legal,
        allow_repeats: *allow_repeats,
        slots: slots(state, decision),
    };
    let mut found = choice.check_listed(tally);
    found.extend(choice.check_unlisted(tally));
    found
}

#[cfg(test)]
#[path = "tests_up_to_targets.rs"]
mod tests_up_to_targets;
