use std::slice;

use crate::engine::actions::ability_cost::mana_costs;
use crate::engine::actions::cast::cost_to_cast;
use crate::engine::actions::legality::{
    castable_ways, check_targets_from, is_bestow, legal_targets_from, ILLEGAL_TARGET,
};
use crate::engine::legal_actions::TargetRequirement;
use crate::game::ability::AbilityCost;
use crate::game::card::ObjectId;
use crate::game::casting::{CastWay, ExileRequirement};
use crate::game::effect::TargetKind;
use crate::game::mana::{ManaCost, ManaSymbol};
use crate::game::stack::{SpellTarget, StackEntryKind};
use crate::game::state::GameState;

use super::super::mana::{tapping_order, ManaSource, ALL_MANA_TYPES};
use super::subject::{card_name, of_target};
use super::trial::{activate, cast as cast_trial, with_mana, CastPlan, Paid, Scratch, Verdict};
use super::{Disagreement, Mismatch, Tally};

/// The id of no player.
const NOBODY: &str = "nobody";
const ACCEPTED: &str = "accepted";
/// The X values a trial tries for a spell or ability whose cost or effect
/// depends on X. One of them is enough to prove a target.
const MAX_TRIAL_X: u32 = 8;
/// A life total the clone can pay a life cost from. The engine checks the
/// targets before the costs, and the clone must reach the payment.
const TRIAL_LIFE: i32 = 1_000;

/// Applies the action with the targets and X to a copy of the game.
type Act<'a> = Box<dyn Fn(&mut GameState, &[SpellTarget], u32) -> Verdict + 'a>;

/// A listed spell or ability with targets.
pub(super) struct Targeted<'a> {
    state: &'a GameState,
    player: &'a str,
    /// What the player does, such as "casting Lightning Bolt".
    label: String,
    requirements: &'a [TargetRequirement],
    /// The spell or the permanent of the ability, so protection is applied.
    source_id: ObjectId,
    /// The mana of the action.
    cost: ManaCost,
    /// CR 107.3: the X values to try, or one zero for an action that has
    /// no X.
    x_values: Vec<u32>,
    /// The mana abilities the action can be paid with, in tapping order.
    sources: Vec<ManaSource>,
    act: Act<'a>,
}

/// A source that is the spell or ability, a target, or a returned attacker
/// would be tapped or sacrificed out from under the action.
fn apart_from(sources: &[ManaSource], excluded: &[ObjectId]) -> Vec<ManaSource> {
    sources
        .iter()
        .filter(|source| !excluded.contains(&source.object_id))
        .cloned()
        .collect()
}

fn x_values(state: &GameState, object_id: ObjectId, cost: &ManaCost) -> Vec<u32> {
    let announces_x = state
        .objects
        .get(&object_id)
        .is_some_and(|card| card.definition.casting.announces_x);
    if announces_x || cost.symbols.contains(&ManaSymbol::X) {
        return (0..=MAX_TRIAL_X).collect();
    }
    vec![0]
}

/// `None` when the spell has no way to be cast, which the bot reports when
/// it casts the spell.
pub(super) fn cast<'a>(
    state: &'a GameState,
    player: &'a str,
    object_id: ObjectId,
    requirements: &'a [TargetRequirement],
    cost: &ManaCost,
    sources: &[ManaSource],
) -> Option<Targeted<'a>> {
    let plan = CastPlan {
        object_id,
        way: *castable_ways(state, player, object_id).ok()?.first()?,
        cost_objects: None,
    };
    Some(Targeted {
        state,
        player,
        label: format!("casting {}", card_name(state, object_id)),
        requirements,
        source_id: object_id,
        cost: cost.clone(),
        x_values: x_values(state, object_id, cost),
        sources: tapping_order(&apart_from(sources, &[object_id]), cost),
        act: Box::new(move |trial, targets, x| cast_trial(trial, player, &plan, targets, x)),
    })
}

/// The other cards in the player's graveyard that pay a cost that exiles
/// cards from it: as many as a count asks for, and every card for a total,
/// which pays whenever some of the cards do.
fn graveyard_payment(
    state: &GameState,
    player: &str,
    spell: ObjectId,
    requirement: ExileRequirement,
) -> Vec<ObjectId> {
    let others = state
        .player_zones
        .get(player)
        .into_iter()
        .flat_map(|zones| zones.graveyard.iter().copied())
        .filter(|card| *card != spell);
    match requirement {
        ExileRequirement::Count(count) | ExileRequirement::UpTo(count) => others
            .take(usize::try_from(count).unwrap_or(usize::MAX))
            .collect(),
        ExileRequirement::CardTypes(_) | ExileRequirement::TotalManaValue(_) => others.collect(),
    }
}

/// CR 702.103a: the card cast with bestow, which has `requirement` as its
/// one target. `None` when the card has no bestow cost to pay now, which
/// the caller reports.
pub(super) fn bestow<'a>(
    state: &'a GameState,
    player: &'a str,
    object_id: ObjectId,
    requirement: &'a TargetRequirement,
    sources: &[ManaSource],
) -> Option<Targeted<'a>> {
    let rules = &state.objects.get(&object_id)?.definition.casting;
    let way = castable_ways(state, player, object_id)
        .ok()?
        .into_iter()
        .find(|way| is_bestow(rules, *way))?;
    let CastWay::Alternative(index) = way else {
        return None;
    };
    let cost_objects = rules
        .alternative_costs
        .get(index)?
        .components
        .iter()
        .find_map(|component| component.exile_requirement())
        .map(|exiled| graveyard_payment(state, player, object_id, exiled));
    let cost = cost_to_cast(state, player, object_id, way)?;
    let plan = CastPlan {
        object_id,
        way,
        cost_objects,
    };
    Some(Targeted {
        state,
        player,
        label: format!("casting {} with bestow", card_name(state, object_id)),
        requirements: slice::from_ref(requirement),
        source_id: object_id,
        x_values: x_values(state, object_id, &cost),
        sources: tapping_order(&apart_from(sources, &[object_id]), &cost),
        cost,
        act: Box::new(move |trial, targets, x| cast_trial(trial, player, &plan, targets, x)),
    })
}

pub(super) fn ability<'a>(
    state: &'a GameState,
    player: &'a str,
    (object_id, ability_index): (ObjectId, usize),
    requirements: &'a [TargetRequirement],
    costs: &[AbilityCost],
    sources: &[ManaSource],
) -> Targeted<'a> {
    let cost = ManaCost {
        symbols: mana_costs(costs)
            .into_iter()
            .flat_map(|cost| cost.symbols)
            .collect(),
    };
    let mut excluded = vec![object_id];
    // CR 702.49a: the cost returns one of the unblocked attackers, so none
    // of them can pay the mana of the same ability.
    if costs.contains(&AbilityCost::ReturnUnblockedAttacker) {
        excluded.extend(state.unblocked_attackers_of(player));
    }
    let payment = cost.clone();
    Targeted {
        state,
        player,
        label: format!(
            "activating ability {ability_index} of {}",
            card_name(state, object_id)
        ),
        requirements,
        source_id: object_id,
        cost,
        x_values: vec![0],
        sources: tapping_order(&apart_from(sources, &excluded), &payment),
        act: Box::new(move |trial, targets, _| {
            activate(trial, player, (object_id, ability_index), &payment, targets)
        }),
    }
}

/// Every target the engine accepts for one of the kinds `kinds`, and
/// every other player and object a client could name. The list and the
/// action check share a predicate, so the check is what proves the list
/// complete. Testing every other object also catches a zone that the
/// listing forgets to walk.
fn candidate_targets(
    state: &GameState,
    player: &str,
    source_id: ObjectId,
    kinds: &[TargetKind],
) -> Vec<SpellTarget> {
    let mut candidates = legal_targets_from(state, player, Some(source_id), kinds);
    for other in every_target(state) {
        if !candidates.contains(&other) {
            candidates.push(other);
        }
    }
    candidates
}

/// The id of no player, every player, every object in every zone, every
/// ability on the stack, and an id no object has.
fn every_target(state: &GameState) -> Vec<SpellTarget> {
    let players = state
        .players
        .iter()
        .map(|player| player.id.clone())
        .chain([NOBODY.to_string()])
        .map(SpellTarget::Player);
    let abilities = state
        .stack
        .entries()
        .iter()
        .filter(|entry| matches!(entry.kind, StackEntryKind::Ability { .. }))
        .map(|entry| entry.id);
    let objects = state
        .objects
        .keys()
        .copied()
        .chain(abilities)
        .chain([state.next_object_id])
        .map(SpellTarget::Object);
    players.chain(objects).collect()
}

fn object_ids(targets: &[SpellTarget]) -> Vec<ObjectId> {
    targets
        .iter()
        .filter_map(|target| match target {
            SpellTarget::Object(object_id) => Some(*object_id),
            SpellTarget::Player(_) => None,
        })
        .collect()
}

impl Targeted<'_> {
    /// The action with every mana source tried that is not a target. A
    /// target that pays for the action can leave the battlefield or change
    /// what it is.
    fn with_mana(&self, targets: &[SpellTarget], x: u32) -> (Verdict, Option<Paid>) {
        let sources = apart_from(&self.sources, &object_ids(targets));
        with_mana(self.state, self.player, &sources, &|trial| {
            (self.act)(trial, targets, x)
        })
    }

    /// The action in the game that paid for the first listed targets, when
    /// none of `targets` was tapped for it.
    fn in_paid_game(
        &self,
        targets: &[SpellTarget],
        paid: Option<&Paid>,
        x: u32,
    ) -> Option<Verdict> {
        let paid = paid?;
        let was_tapped = object_ids(targets)
            .iter()
            .any(|object_id| paid.tapped.contains(object_id));
        if was_tapped {
            return None;
        }
        Some((self.act)(&mut paid.state.clone(), targets, x))
    }

    /// The action on a copy with enough mana of every type in the pool.
    /// This checks the target when the game has no mana in play, such as
    /// after the bot has tapped out.
    fn with_filled_pool(&self, targets: &[SpellTarget], x: u32) -> Verdict {
        let mut trial = self.state.clone();
        let Some(player) = trial.get_player_mut(self.player) else {
            return Verdict::Unsettled;
        };
        let x_symbols = self
            .cost
            .symbols
            .iter()
            .filter(|symbol| **symbol == ManaSymbol::X)
            .count();
        let x_mana = if x_symbols == 0 {
            0
        } else {
            x.saturating_mul(u32::try_from(x_symbols).unwrap_or(u32::MAX))
        };
        player.life_total = player.life_total.max(TRIAL_LIFE);
        let amount = self.cost.mana_value().saturating_add(x_mana);
        for mana_type in ALL_MANA_TYPES {
            player.mana_pool.add(mana_type, amount);
        }
        (self.act)(&mut trial, targets, x)
    }

    /// The verdict of a listed target, on a copy that may have paid for
    /// the first listed targets. The bool says whether the pool was filled.
    fn listed_at(&self, targets: &[SpellTarget], paid: Option<&Paid>, x: u32) -> (Verdict, bool) {
        let first = match self.in_paid_game(targets, paid, x) {
            Some(Verdict::Unpaid) | None => self.with_mana(targets, x).0,
            Some(verdict) => verdict,
        };
        match first {
            Verdict::Unpaid => (self.with_filled_pool(targets, x), true),
            verdict => (verdict, false),
        }
    }

    /// The verdict of an unlisted target, on a copy that refuses it and
    /// is thrown away otherwise. An accepted cast or a payment refusal
    /// proves that the target passed. Any other answer leaves the caller
    /// to check the target directly.
    fn unlisted_at(&self, scratch: &mut Scratch<'_>, targets: &[SpellTarget], x: u32) -> Verdict {
        let verdict = (self.act)(scratch.game(), targets, x);
        if verdict == Verdict::RefusedTarget {
            return verdict;
        }
        scratch.throw_away();
        match verdict {
            // The engine checks targets before it pays, so both answers
            // prove that the target passed.
            Verdict::Accepted | Verdict::Unpaid => Verdict::Accepted,
            // A refusal or a choice before or after the target check does
            // not prove where the target stands.
            Verdict::RefusedTarget | Verdict::Refused(_) | Verdict::Unsettled => Verdict::Unsettled,
        }
    }

    /// CR 601.2c: the target check of the action, called directly when a
    /// cost or a choice stops the action before it reaches its targets.
    fn target_allowed(&self, index: usize, targets: &[SpellTarget]) -> bool {
        check_targets_from(
            self.state,
            self.player,
            Some(self.source_id),
            slice::from_ref(&self.requirements[index].kinds),
            targets,
        )
        .is_ok()
    }

    fn disagreement(
        &self,
        mismatch: Mismatch,
        index: usize,
        target: &SpellTarget,
        answer: &str,
    ) -> Disagreement {
        let subject = of_target(self.state, self.player, target);
        let subject = if self.requirements.len() > 1 {
            format!("{subject} as target {}", index + 1)
        } else {
            subject
        };
        Disagreement {
            mismatch,
            action: self.label.clone(),
            subject,
            answer: answer.to_string(),
        }
    }

    /// CR 601.2c: every listed target is accepted, and every other player
    /// and object is refused. Each trial changes one target and keeps the
    /// first listed target of the other requirements. An action with X
    /// needs only one X that accepts a listed target or refuses an
    /// unlisted one.
    pub(super) fn check(&self, tally: &mut Tally) -> Vec<Disagreement> {
        let first_listed: Option<Vec<SpellTarget>> = self
            .requirements
            .iter()
            .map(|requirement| requirement.legal_targets.first().cloned())
            .collect();
        let Some(first_listed) = first_listed else {
            return vec![];
        };
        let (_, paid) = self.with_mana(&first_listed, 0);
        let mut found = vec![];
        for (index, requirement) in self.requirements.iter().enumerate() {
            let candidates =
                candidate_targets(self.state, self.player, self.source_id, &requirement.kinds);
            let aimed_at = |target: &SpellTarget| {
                let mut targets = first_listed.clone();
                targets[index] = target.clone();
                targets
            };
            for target in &requirement.legal_targets {
                tally.listed_targets += 1;
                let targets = aimed_at(target);
                let mut filled = false;
                let mut refused = false;
                let mut unpaid = false;
                let mut unsettled = false;
                let mut accepted = false;
                for &x in &self.x_values {
                    let (verdict, used_pool) = self.listed_at(&targets, paid.as_ref(), x);
                    filled |= used_pool;
                    match verdict {
                        Verdict::Accepted => {
                            accepted = true;
                            break;
                        }
                        Verdict::RefusedTarget => refused = true,
                        Verdict::Unpaid => unpaid = true,
                        Verdict::Unsettled => unsettled = true,
                        Verdict::Refused(_) => {}
                    }
                }
                tally.filled_pools += u64::from(filled);
                if accepted {
                    continue;
                }
                if unpaid {
                    // The target check passed, and only the payment failed.
                    tally.unpaid += 1;
                } else if (refused && !unsettled) || !self.target_allowed(index, &targets) {
                    found.push(self.disagreement(
                        Mismatch::ListedTargetRefused,
                        index,
                        target,
                        ILLEGAL_TARGET,
                    ));
                } else {
                    tally.unsettled += 1;
                }
            }

            let mut untapped = Scratch::new(self.state);
            let mut paid_for = paid.as_ref().map(|paid| Scratch::new(&paid.state));
            let unlisted = candidates
                .iter()
                .filter(|target| !requirement.legal_targets.contains(target));
            for target in unlisted {
                tally.unlisted_targets += 1;
                let targets = aimed_at(target);
                let was_tapped = paid.as_ref().is_some_and(|paid| {
                    object_ids(&targets)
                        .iter()
                        .any(|object_id| paid.tapped.contains(object_id))
                });
                let scratch = match &mut paid_for {
                    Some(paid_for) if !was_tapped => paid_for,
                    _ => &mut untapped,
                };
                let mut accepted = false;
                for &x in &self.x_values {
                    match self.unlisted_at(scratch, &targets, x) {
                        Verdict::Accepted => {
                            accepted = true;
                            break;
                        }
                        Verdict::Unsettled => {
                            if self.target_allowed(index, &targets) {
                                accepted = true;
                                break;
                            }
                        }
                        Verdict::RefusedTarget | Verdict::Unpaid | Verdict::Refused(_) => {}
                    }
                }
                if accepted {
                    found.push(self.disagreement(
                        Mismatch::UnlistedTargetAccepted,
                        index,
                        target,
                        ACCEPTED,
                    ));
                }
            }
        }
        found
    }
}
