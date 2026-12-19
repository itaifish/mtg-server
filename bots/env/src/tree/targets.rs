//! The target sub-points of a spell that is not modal and of an activated
//! ability: one slot at a time, in printed order (CR 601.2c).

use mtg_bots_contract::view::Candidate;
use mtg_bots_contract::vocab::{CandKind, DecisionKind};
use mtg_engine::engine::legal_actions::TargetRequirement;
use mtg_engine::game::stack::SpellTarget;

use super::{candidate, Child, Ctx};
use crate::fault::EnvFault;
use crate::oracle::matching::{has_complete_matching, hopcroft_karp};

pub(crate) const KIND: DecisionKind = DecisionKind::Target;

/// The legal targets of each slot, as the engine lists them, and how many
/// slots must get a target.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct TargetSlots {
    legal: Vec<Vec<SpellTarget>>,
    fewest: usize,
}

impl TargetSlots {
    pub(crate) fn of(requirements: &[TargetRequirement], fewest: Option<usize>) -> Self {
        Self {
            legal: requirements
                .iter()
                .map(|requirement| requirement.legal_targets.clone())
                .collect(),
            fewest: fewest.unwrap_or(requirements.len()).min(requirements.len()),
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.legal.is_empty()
    }

    pub(crate) fn len(&self) -> usize {
        self.legal.len()
    }

    /// Whether `chosen` may stop here, with the later slots empty.
    pub(crate) fn may_stop(&self, chosen: &[SpellTarget]) -> bool {
        chosen.len() >= self.fewest
    }

    /// The candidates for the next slot after `chosen`. Each comes with the
    /// target it picks. The caller adds the candidate that stops.
    ///
    /// With `different`, a target already chosen is not listed again, as
    /// the engine requires of an activated ability (CR 115.3).
    pub(crate) fn next(
        &self,
        ctx: &Ctx,
        chosen: &[SpellTarget],
        different: bool,
    ) -> Result<Vec<(Candidate, SpellTarget)>, EnvFault> {
        let Some(legal) = self.legal.get(chosen.len()) else {
            return Ok(vec![]);
        };
        legal
            .iter()
            .filter(|target| !different || !chosen.contains(target))
            .map(|target| {
                let kind = match target {
                    SpellTarget::Player(_) => CandKind::TargetPlayer,
                    SpellTarget::Object(_) => CandKind::TargetObject,
                };
                Ok((
                    candidate(kind, [Some(ctx.target(target, KIND)?), None]),
                    target.clone(),
                ))
            })
            .collect()
    }

    /// The target a different-target matching of the required slots gives
    /// the next slot, so a search tries the completion most likely to be
    /// accepted first.
    fn witness(&self, chosen: &[SpellTarget]) -> Option<SpellTarget> {
        let start = chosen.len();
        let end = self.fewest.max(start + 1).min(self.legal.len());
        let mut pool: Vec<SpellTarget> = vec![];
        let slots: Vec<Vec<usize>> = self.legal[start..end]
            .iter()
            .map(|legal| {
                legal
                    .iter()
                    .filter(|target| !chosen.contains(target))
                    .map(
                        |target| match pool.iter().position(|known| known == target) {
                            Some(index) => index,
                            None => {
                                pool.push(target.clone());
                                pool.len() - 1
                            }
                        },
                    )
                    .collect()
            })
            .collect();
        hopcroft_karp(&slots, pool.len())
            .first()
            .copied()
            .flatten()
            .map(|index| pool[index].clone())
    }

    /// Whether the required slots after `chosen` can each get a different
    /// target that is not already chosen.
    pub(crate) fn can_finish_different(&self, chosen: &[SpellTarget]) -> bool {
        let start = chosen.len().min(self.legal.len());
        let end = self.fewest.max(start).min(self.legal.len());
        let mut pool: Vec<SpellTarget> = vec![];
        let slots: Vec<Vec<usize>> = self.legal[start..end]
            .iter()
            .map(|legal| {
                legal
                    .iter()
                    .filter(|target| !chosen.contains(target))
                    .map(
                        |target| match pool.iter().position(|known| known == target) {
                            Some(index) => index,
                            None => {
                                pool.push(target.clone());
                                pool.len() - 1
                            }
                        },
                    )
                    .collect()
            })
            .collect();
        has_complete_matching(&slots, pool.len())
    }

    /// `children` with the matching's choice for the next slot first.
    pub(crate) fn order(
        &self,
        chosen: &[SpellTarget],
        children: Vec<Child>,
        picks: impl Fn(&Child) -> Option<SpellTarget>,
    ) -> Vec<Child> {
        let Some(witness) = self.witness(chosen) else {
            return children;
        };
        let (mut first, rest): (Vec<Child>, Vec<Child>) = children
            .into_iter()
            .partition(|child| picks(child).as_ref() == Some(&witness));
        first.extend(rest);
        first
    }
}
