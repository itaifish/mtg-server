use crate::engine::actions::legality::ILLEGAL_TARGET;
use crate::game::stack::SpellTarget;

use super::super::trial::Verdict;
use super::super::{Disagreement, Mismatch, Tally};
use super::{Targeted, ACCEPTED};

impl Targeted<'_> {
    /// CR 601.2c: the fewest targets the action takes, which is every
    /// requirement unless the engine listed fewer.
    fn least(&self) -> usize {
        self.fewest
            .unwrap_or(self.requirements.len())
            .min(self.requirements.len())
    }

    /// A listed target for each of the first `count` requirements. An
    /// action with a variable number of targets gets different ones, since
    /// CR 115.3 refuses a repeat. `None` when there are too few.
    fn first_targets(&self, count: usize) -> Option<Vec<SpellTarget>> {
        let mut targets: Vec<SpellTarget> = Vec::with_capacity(count);
        for requirement in &self.requirements[..count] {
            let listed = &requirement.legal_targets;
            let next = if self.fewest.is_some() {
                listed.iter().find(|listed| !targets.contains(listed))
            } else {
                listed.first()
            };
            targets.push(next?.clone());
        }
        Some(targets)
    }

    fn count_disagreement(&self, mismatch: Mismatch, count: usize, answer: &str) -> Disagreement {
        Disagreement {
            mismatch,
            action: self.label.clone(),
            subject: format!("{count} targets"),
            answer: answer.to_string(),
        }
    }

    /// CR 601.2c: the action is accepted with the fewest targets listed.
    /// `check` already tries an action that needs every target with one
    /// target in each requirement, so only a listed fewest is tried here.
    fn fewest_refused(&self, targets: &[SpellTarget], tally: &mut Tally) -> Option<Disagreement> {
        self.fewest?;
        let mut refusal = None;
        let mut unsettled = false;
        for x in self.trial_x() {
            match self.listed_at(targets, None, x).0 {
                Verdict::Accepted => return None,
                Verdict::Unpaid => {
                    tally.unpaid += 1;
                    return None;
                }
                Verdict::Unsettled => unsettled = true,
                Verdict::RefusedTarget => refusal = Some(ILLEGAL_TARGET.to_string()),
                Verdict::Refused(reason) => refusal = Some(reason),
            }
        }
        match refusal {
            Some(reason) if !unsettled => Some(self.count_disagreement(
                Mismatch::FewestTargetsRefused,
                targets.len(),
                &reason,
            )),
            _ => {
                tally.unsettled += 1;
                None
            }
        }
    }

    /// CR 601.2c: the action is refused with one target fewer than the
    /// fewest listed. The engine checks the targets before it pays, so an
    /// unpaid trial also accepted them.
    fn fewer_accepted(&self, targets: &[SpellTarget]) -> Option<Disagreement> {
        let accepted = self.trial_x().into_iter().any(|x| {
            let verdict = (self.act)(&mut self.state.clone(), targets, x);
            matches!(verdict, Verdict::Accepted | Verdict::Unpaid)
        });
        accepted.then(|| {
            self.count_disagreement(Mismatch::FewerTargetsAccepted, targets.len(), ACCEPTED)
        })
    }

    /// CR 601.2c: a spell that the engine did not list is refused with the
    /// fewest targets it takes. `None` when it has too few legal targets
    /// to try.
    pub(in super::super) fn unlisted_accepted(&self) -> Option<Disagreement> {
        let targets = self.first_targets(self.least())?;
        let accepted = self.trial_x().into_iter().any(|x| {
            let verdict = (self.act)(&mut self.state.clone(), &targets, x);
            matches!(verdict, Verdict::Accepted | Verdict::Unpaid)
        });
        accepted.then(|| {
            self.count_disagreement(Mismatch::UnlistedSpellAccepted, targets.len(), ACCEPTED)
        })
    }

    /// The listed fewest targets are accepted and one fewer is refused.
    pub(in super::super) fn check_count(&self, tally: &mut Tally) -> Vec<Disagreement> {
        let least = self.least();
        let Some(targets) = self.first_targets(least) else {
            tally.unsettled += 1;
            return vec![];
        };
        tally.target_counts += 1;
        let fewer = least
            .checked_sub(1)
            .and_then(|fewer| self.fewer_accepted(&targets[..fewer]));
        self.fewest_refused(&targets, tally)
            .into_iter()
            .chain(fewer)
            .collect()
    }
}
