use std::ops::ControlFlow;

use crate::game::card::ObjectId;
use crate::game::effect::extended::target_relations;
use crate::game::effect::TargetKind;
use crate::game::stack::SpellTarget;
use crate::game::state::GameState;

use super::targets::{is_legal_target_among, legal_targets_from};

/// CR 601.2c: the choices for one target of a spell or ability.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TargetChoices {
    /// CR 115.1: every player and object that can be this target. For a
    /// target with a relation, each is legal with some choice of the other
    /// target.
    pub(crate) legal: Vec<SpellTarget>,
    pub(crate) relation: Option<RelatedTargets>,
}

/// CR 115.1: the choices for a target that depends on an earlier one, such
/// as "target creature that player controls".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelatedTargets {
    /// The index of the earlier target.
    pub of_target: usize,
    /// Each legal choice of the earlier target, with the legal choices of
    /// this target when the earlier target is that one.
    pub choices: Vec<(SpellTarget, Vec<SpellTarget>)>,
}

/// CR 601.2c: two targets of one spell or ability, of which one names the
/// other.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Pair {
    later: usize,
    earlier: usize,
}

/// CR 601.2c: the targets of one spell or ability, which its controller
/// chooses together.
struct Choosing<'a> {
    state: &'a GameState,
    who: (&'a str, Option<ObjectId>),
    requirements: &'a [Vec<TargetKind>],
    named_by: Vec<Vec<usize>>,
    /// CR 115.1: the choices for each target when no relation to another
    /// target is checked.
    alone: Vec<Vec<SpellTarget>>,
    different: bool,
}

impl<'a> Choosing<'a> {
    fn new(
        state: &'a GameState,
        who: (&'a str, Option<ObjectId>),
        requirements: &'a [Vec<TargetKind>],
        different: bool,
    ) -> Self {
        let (controller, source_id) = who;
        let mut named_by = vec![vec![]; requirements.len()];
        for relation in target_relations(requirements) {
            named_by[relation.of_target].push(relation.target);
        }
        Self {
            state,
            who,
            requirements,
            named_by,
            alone: requirements
                .iter()
                .map(|kinds| legal_targets_from(state, controller, source_id, kinds))
                .collect(),
            different,
        }
    }

    fn pairs(&self) -> Vec<Pair> {
        let mut pairs: Vec<Pair> = self
            .named_by
            .iter()
            .enumerate()
            .flat_map(|(named, by)| {
                by.iter().map(move |target| Pair {
                    later: named.max(*target),
                    earlier: named.min(*target),
                })
            })
            .collect();
        pairs.sort_unstable();
        pairs.dedup();
        pairs
    }

    /// CR 115.1: whether the target at `index` is legal with the others in
    /// `chosen`, and each of those that names it is legal with it.
    fn fits(&self, chosen: &[Option<SpellTarget>], index: usize) -> bool {
        let is_legal = |target: usize| {
            chosen[target].as_ref().is_none_or(|choice| {
                let kinds = &self.requirements[target];
                is_legal_target_among(self.state, self.who, kinds, choice, chosen)
            })
        };
        is_legal(index) && self.named_by[index].iter().all(|target| is_legal(*target))
    }

    /// CR 601.2c: calls `visit` with each legal choice of the targets at
    /// `open` together with the targets already in `chosen`, until `visit`
    /// breaks.
    fn each(
        &self,
        chosen: &mut [Option<SpellTarget>],
        open: &[usize],
        visit: &mut impl FnMut(&[Option<SpellTarget>]) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        let Some((&index, rest)) = open.split_first() else {
            return visit(chosen);
        };
        for candidate in &self.alone[index] {
            let taken = chosen.iter().flatten().any(|target| target == candidate);
            if self.different && taken {
                continue;
            }
            chosen[index] = Some(candidate.clone());
            if self.fits(chosen, index) {
                self.each(chosen, rest, visit)?;
            }
        }
        chosen[index] = None;
        ControlFlow::Continue(())
    }

    /// CR 601.2c: the targets that the legal choices of the related
    /// targets hold, for a spell or ability that takes at least `required`
    /// targets.
    fn found(&self, pairs: &[Pair], required: usize) -> Found {
        // CR 601.2c: "up to" targets are chosen in order, so the target at
        // an index is chosen with every target before it.
        let chosen_with = |index: usize| required.max(index + 1);
        let count = self.requirements.len();
        let related: Vec<usize> = (0..count)
            .filter(|index| is_related(pairs, *index))
            .collect();
        let mut lengths: Vec<usize> = related.iter().map(|index| chosen_with(*index)).collect();
        lengths.dedup();

        let mut found = Found {
            legal: vec![vec![]; count],
            together: vec![vec![]; pairs.len()],
        };
        for length in lengths {
            let open: Vec<usize> = related
                .iter()
                .copied()
                .filter(|index| *index < length)
                .collect();
            let _ = self.each(&mut vec![None; count], &open, &mut |chosen| {
                found.add(chosen, pairs, |index| chosen_with(index) == length);
                ControlFlow::Continue(())
            });
        }
        found
    }

    fn kept(&self, index: usize, found: &[SpellTarget]) -> Vec<SpellTarget> {
        self.alone[index]
            .iter()
            .filter(|target| found.contains(target))
            .cloned()
            .collect()
    }

    fn relation(&self, index: usize, pairs: &[Pair], found: &Found) -> Option<RelatedTargets> {
        let (pair, together) = pairs
            .iter()
            .zip(&found.together)
            .find(|(pair, _)| pair.later == index)?;
        let choices = self
            .kept(pair.earlier, &found.legal[pair.earlier])
            .into_iter()
            .map(|earlier| {
                let related = self.alone[index]
                    .iter()
                    .filter(|later| together.iter().any(|(a, b)| *a == earlier && b == *later))
                    .cloned()
                    .collect();
                (earlier, related)
            })
            .collect();
        Some(RelatedTargets {
            of_target: pair.earlier,
            choices,
        })
    }
}

fn is_related(pairs: &[Pair], index: usize) -> bool {
    pairs
        .iter()
        .any(|pair| [pair.later, pair.earlier].contains(&index))
}

struct Found {
    legal: Vec<Vec<SpellTarget>>,
    together: Vec<Vec<(SpellTarget, SpellTarget)>>,
}

impl Found {
    fn add(
        &mut self,
        chosen: &[Option<SpellTarget>],
        pairs: &[Pair],
        counts: impl Fn(usize) -> bool,
    ) {
        for (index, target) in chosen.iter().enumerate() {
            let new = target
                .as_ref()
                .filter(|target| counts(index) && !self.legal[index].contains(target));
            self.legal[index].extend(new.cloned());
        }
        for (together, pair) in self.together.iter_mut().zip(pairs) {
            let (Some(earlier), Some(later)) = (&chosen[pair.earlier], &chosen[pair.later]) else {
                continue;
            };
            let is_new = !together.iter().any(|(a, b)| a == earlier && b == later);
            if counts(pair.later) && is_new {
                together.push((earlier.clone(), later.clone()));
            }
        }
    }
}

/// CR 601.2c, 115.1: the choices for each target of `requirements`, in
/// order. `fewest` is the fewest targets the spell or ability takes, or
/// `None` when it takes every one.
///
/// Each choice of a target with a relation is legal together with some
/// choice of every other target the spell or ability must have. The later
/// target of a relation lists its choices for each choice of the earlier
/// one. A target with relations to two earlier targets lists them for the
/// first of the two.
pub(crate) fn target_choices(
    state: &GameState,
    who: (&str, Option<ObjectId>),
    requirements: &[Vec<TargetKind>],
    fewest: Option<usize>,
) -> Vec<TargetChoices> {
    let choosing = Choosing::new(state, who, requirements, false);
    let pairs = choosing.pairs();
    let unrelated = |legal: Vec<SpellTarget>| TargetChoices {
        legal,
        relation: None,
    };
    if pairs.is_empty() {
        return choosing.alone.into_iter().map(unrelated).collect();
    }
    let found = choosing.found(&pairs, fewest.unwrap_or(requirements.len()));
    (0..requirements.len())
        .map(|index| {
            if !is_related(&pairs, index) {
                return unrelated(choosing.alone[index].clone());
            }
            TargetChoices {
                legal: choosing.kept(index, &found.legal[index]),
                relation: choosing.relation(index, &pairs, &found),
            }
        })
        .collect()
}

/// CR 601.2c: the choices for the target after `chosen`, for a spell that
/// takes a different target for each of `requirements`. Each choice is
/// legal with `chosen` and leaves a legal choice for every later target.
pub(crate) fn next_target_choices(
    state: &GameState,
    who: (&str, Option<ObjectId>),
    requirements: &[Vec<TargetKind>],
    chosen: &[SpellTarget],
) -> Vec<SpellTarget> {
    next_choices(state, who, requirements, chosen, true)
}

/// CR 115.3: `next_target_choices` for a spell that uses the word "target"
/// once for each of `requirements`, so one player or object can be two of
/// its targets.
pub(crate) fn next_repeatable_target_choices(
    state: &GameState,
    who: (&str, Option<ObjectId>),
    requirements: &[Vec<TargetKind>],
    chosen: &[SpellTarget],
) -> Vec<SpellTarget> {
    next_choices(state, who, requirements, chosen, false)
}

fn next_choices(
    state: &GameState,
    who: (&str, Option<ObjectId>),
    requirements: &[Vec<TargetKind>],
    chosen: &[SpellTarget],
    different: bool,
) -> Vec<SpellTarget> {
    let count = requirements.len();
    let index = chosen.len();
    if index >= count {
        return vec![];
    }
    let choosing = Choosing::new(state, who, requirements, different);
    let later: Vec<usize> = (index + 1..count).collect();
    let mut trial: Vec<Option<SpellTarget>> = chosen.iter().cloned().map(Some).collect();
    trial.resize(count, None);
    choosing.alone[index]
        .iter()
        .filter(|candidate| {
            if different && chosen.contains(candidate) {
                return false;
            }
            trial[index] = Some((*candidate).clone());
            let found = choosing.fits(&trial, index)
                && choosing
                    .each(&mut trial, &later, &mut |_| ControlFlow::Break(()))
                    .is_break();
            trial[index..].fill(None);
            found
        })
        .cloned()
        .collect()
}

#[cfg(test)]
#[path = "tests_relations.rs"]
mod tests;
#[cfg(test)]
#[path = "tests_next_repeatable_target.rs"]
mod tests_next_repeatable_target;
#[cfg(test)]
#[path = "tests_next_target.rs"]
mod tests_next_target;
