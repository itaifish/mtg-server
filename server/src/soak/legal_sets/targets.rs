use std::iter;
use std::slice;

use crate::engine::actions::ability_cost::mana_costs;
use crate::engine::actions::cast::cost_to_cast;
use crate::engine::actions::legality::{
    castable_ways, check_targets_from, choosable_modes, is_bestow, legal_targets_from,
    ILLEGAL_TARGET, UNANNOUNCED_X,
};
use crate::engine::legal_actions::TargetRequirement;
use crate::game::ability::AbilityCost;
use crate::game::card::ObjectId;
use crate::game::casting::{CastWay, ExileRequirement, ModeEffect, Modes};
use crate::game::effect::extended::bind_x_in_kinds;
use crate::game::effect::{target_requirements, TargetKind};
use crate::game::mana::{ManaCost, ManaSymbol};
use crate::game::stack::{SpellTarget, StackEntryKind};
use crate::game::state::GameState;

use super::super::mana::{tapping_order, ManaSource, ALL_MANA_TYPES};
use super::super::related_targets::related_to;
use super::subject::{card_name, of_target};
use super::trial::{activate, cast as cast_trial, with_mana, CastPlan, Paid, Scratch, Verdict};
use super::{Disagreement, Mismatch, Tally};

/// The id of no player.
const NOBODY: &str = "nobody";
const ACCEPTED: &str = "accepted";
/// The X values a trial tries for a spell or ability whose cost or effect
/// depends on X. One of them is enough to prove a target.
const MAX_TRIAL_X: u32 = 8;
const NO_X_VALUE: u32 = 0;
/// The X values of an action with no X.
const NO_X: [u32; 1] = [NO_X_VALUE];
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
    requirements: Vec<TargetRequirement>,
    /// The spell or the permanent of the ability, so protection is applied.
    source_id: ObjectId,
    /// The mana of the action.
    cost: ManaCost,
    /// CR 107.3: the X values to try, or one zero for an action that has
    /// no X.
    x_values: Vec<u32>,
    /// The mana abilities the action can be paid with, in tapping order.
    sources: Vec<ManaSource>,
    /// CR 601.2c, 115.3: the fewest targets of an action that takes a
    /// variable number of different targets, such as Ral's -2. `None`
    /// when the action declares a target for every requirement.
    fewest: Option<usize>,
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
    NO_X.to_vec()
}

/// The ways the player can cast the spell now, in the engine's order.
/// Bestow is left out: its one target is of another kind than the
/// targets of the spell.
fn spell_ways(state: &GameState, player: &str, object_id: ObjectId) -> Vec<CastWay> {
    let Some(card) = state.objects.get(&object_id) else {
        return vec![];
    };
    castable_ways(state, player, object_id)
        .unwrap_or_default()
        .into_iter()
        .filter(|way| !is_bestow(&card.definition.casting, *way))
        .collect()
}

/// The engine lists the cost of the first castable way, so the cost of
/// each other way comes from `cost_to_cast`.
fn cost_of_way(
    state: &GameState,
    player: &str,
    object_id: ObjectId,
    way: CastWay,
    listed: &ManaCost,
) -> ManaCost {
    let first = castable_ways(state, player, object_id)
        .ok()
        .and_then(|ways| ways.first().copied());
    if first == Some(way) {
        return listed.clone();
    }
    cost_to_cast(state, player, object_id, way).unwrap_or_else(|| listed.clone())
}

fn cost_objects(
    state: &GameState,
    player: &str,
    object_id: ObjectId,
    way: CastWay,
) -> Option<Vec<ObjectId>> {
    let CastWay::Alternative(index) = way else {
        return None;
    };
    state
        .objects
        .get(&object_id)?
        .definition
        .casting
        .alternative_costs
        .get(index)?
        .components
        .iter()
        .find_map(|component| component.exile_requirement())
        .map(|exiled| graveyard_payment(state, player, object_id, exiled))
}

fn way_label(state: &GameState, object_id: ObjectId, way: CastWay) -> String {
    let name = card_name(state, object_id);
    let kind = match way {
        CastWay::Normal => None,
        CastWay::Alternative(index) => state
            .objects
            .get(&object_id)
            .and_then(|card| card.definition.casting.alternative_costs.get(index))
            .map(|cost| cost.kind.label()),
    };
    match kind {
        Some(kind) => format!("casting {name} for its {kind} cost"),
        None => format!("casting {name}"),
    }
}

fn spell<'a>(
    state: &'a GameState,
    player: &'a str,
    label: String,
    requirements: Vec<TargetRequirement>,
    (plan, fewest): (CastPlan, Option<usize>),
    cost: ManaCost,
    sources: &[ManaSource],
) -> Targeted<'a> {
    let object_id = plan.object_id;
    Targeted {
        state,
        player,
        label,
        requirements,
        source_id: object_id,
        x_values: x_values(state, object_id, &cost),
        sources: tapping_order(&apart_from(sources, &[object_id]), &cost),
        cost,
        fewest,
        act: Box::new(move |trial, targets, x| cast_trial(trial, player, &plan, targets, x)),
    }
}

/// The spell cast each way the player can cast it now, with the fewest
/// targets the engine listed. Empty when there is no way, which the bot
/// reports when it casts the spell.
pub(super) fn cast<'a>(
    state: &'a GameState,
    player: &'a str,
    object_id: ObjectId,
    (requirements, fewest): (&[TargetRequirement], Option<usize>),
    cost: &ManaCost,
    sources: &[ManaSource],
) -> Vec<Targeted<'a>> {
    spell_ways(state, player, object_id)
        .into_iter()
        .map(|way| {
            let plan = CastPlan {
                object_id,
                way,
                cost_objects: cost_objects(state, player, object_id, way),
                modes: None,
            };
            spell(
                state,
                player,
                way_label(state, object_id, way),
                requirements.to_vec(),
                (plan, fewest),
                cost_of_way(state, player, object_id, way, cost),
                sources,
            )
        })
        .collect()
}

fn has_fixed_targets(modes: &Modes, mode: u32) -> bool {
    modes
        .options
        .get(usize::try_from(mode).unwrap_or(usize::MAX))
        .is_some_and(|option| match &option.effect {
            ModeEffect::Fixed(effect) => !target_requirements(effect).is_empty(),
            ModeEffect::PerTarget { .. } => false,
        })
}

fn is_fixed(modes: &Modes, mode: u32) -> bool {
    modes
        .options
        .get(usize::try_from(mode).unwrap_or(usize::MAX))
        .is_some_and(|option| matches!(option.effect, ModeEffect::Fixed(_)))
}

/// CR 700.2a: for each choosable mode with targets, a set of as many modes
/// as the spell needs, made of that mode and the first other choosable
/// modes. A mode with "up to N" targets is left out, since the caster
/// also chooses how many targets it has.
pub(super) fn mode_sets(modes: &Modes, choosable: &[u32]) -> Vec<Vec<u32>> {
    let fixed: Vec<u32> = choosable
        .iter()
        .copied()
        .filter(|mode| is_fixed(modes, *mode))
        .collect();
    let needed = usize::try_from(modes.min.max(1)).unwrap_or(usize::MAX);
    let mut sets: Vec<Vec<u32>> = fixed
        .iter()
        .copied()
        .filter(|mode| has_fixed_targets(modes, *mode))
        .map(|mode| {
            let others = fixed.iter().copied().filter(|other| *other != mode);
            let mut set: Vec<u32> = iter::once(mode)
                .chain(others.take(needed.saturating_sub(1)))
                .collect();
            set.sort_unstable();
            set
        })
        .filter(|set| set.len() == needed)
        .collect();
    sets.sort();
    sets.dedup();
    sets
}

/// CR 601.2c: the targets of the chosen modes in printed order, each with
/// the players and objects the engine accepts for it.
fn mode_requirements(
    state: &GameState,
    player: &str,
    object_id: ObjectId,
    modes: &Modes,
    chosen: &[u32],
    x: u32,
) -> Vec<TargetRequirement> {
    chosen
        .iter()
        .filter_map(|mode| modes.options.get(usize::try_from(*mode).ok()?))
        .filter_map(|option| match &option.effect {
            ModeEffect::Fixed(effect) => Some(target_requirements(effect)),
            ModeEffect::PerTarget { .. } => None,
        })
        .flatten()
        .map(|mut kinds| {
            bind_x_in_kinds(&mut kinds, x);
            let legal_targets = legal_targets_from(state, player, Some(object_id), &kinds);
            TargetRequirement {
                kinds,
                legal_targets,
                relation: None,
            }
        })
        .collect()
}

/// CR 700.2: a modal spell lists no targets, since they depend on the
/// modes. Each set of modes from `mode_sets` is cast each way the player
/// can cast the spell now, with the targets that the engine finds for
/// those modes. A spell with X lists the targets of any X, as the engine
/// does before X is announced, and each target needs only one X that the
/// engine accepts.
pub(super) fn modal<'a>(
    state: &'a GameState,
    player: &'a str,
    object_id: ObjectId,
    cost: &ManaCost,
    sources: &[ManaSource],
) -> Vec<Targeted<'a>> {
    let Some(rules) = state
        .objects
        .get(&object_id)
        .map(|card| &card.definition.casting)
    else {
        return vec![];
    };
    let Some(modes) = &rules.modes else {
        return vec![];
    };
    let x = if x_values(state, object_id, cost) == NO_X {
        NO_X_VALUE
    } else {
        UNANNOUNCED_X
    };
    // CR 702.102c: a fused split spell is cast only from the hand.
    let in_hand = state.is_in_hand(player, object_id);
    let choosable: Vec<u32> = choosable_modes(state, player, modes, x)
        .into_iter()
        .filter(|mode| in_hand || rules.fused_mode != Some(*mode))
        .collect();
    let sets = mode_sets(modes, &choosable);
    let mut found = vec![];
    for way in spell_ways(state, player, object_id) {
        for chosen in &sets {
            let plan = CastPlan {
                object_id,
                way,
                cost_objects: cost_objects(state, player, object_id, way),
                modes: Some(chosen.clone()),
            };
            found.push(spell(
                state,
                player,
                format!("{} with modes {chosen:?}", way_label(state, object_id, way)),
                mode_requirements(state, player, object_id, modes, chosen, x),
                (plan, None),
                cost_of_way(state, player, object_id, way, cost),
                sources,
            ));
        }
    }
    found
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
    requirement: &TargetRequirement,
    sources: &[ManaSource],
) -> Option<Targeted<'a>> {
    let rules = &state.objects.get(&object_id)?.definition.casting;
    let way = castable_ways(state, player, object_id)
        .ok()?
        .into_iter()
        .find(|way| is_bestow(rules, *way))?;
    let cost = cost_to_cast(state, player, object_id, way)?;
    let plan = CastPlan {
        object_id,
        way,
        cost_objects: cost_objects(state, player, object_id, way),
        modes: None,
    };
    Some(spell(
        state,
        player,
        format!("casting {} with bestow", card_name(state, object_id)),
        vec![requirement.clone()],
        (plan, None),
        cost,
        sources,
    ))
}

/// The ability activated with the fewest targets the engine listed.
pub(super) fn ability<'a>(
    state: &'a GameState,
    player: &'a str,
    (object_id, ability_index): (ObjectId, usize),
    (requirements, fewest): (&[TargetRequirement], Option<usize>),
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
        requirements: requirements.to_vec(),
        source_id: object_id,
        cost,
        x_values: x_values(state, object_id, &payment),
        sources: tapping_order(&apart_from(sources, &excluded), &payment),
        fewest,
        act: Box::new(move |trial, targets, x| {
            activate(
                trial,
                player,
                (object_id, ability_index),
                (&payment, x),
                targets,
            )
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
pub(super) fn every_target(state: &GameState) -> Vec<SpellTarget> {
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
    /// The X values to try with `targets`. An action with X also tries the
    /// mana value of each object it targets. A target with "mana value X or
    /// less" can be above the trial values: Ulamog, the Ceaseless Hunger has
    /// mana value 10.
    fn x_values_for(&self, targets: &[SpellTarget]) -> Vec<u32> {
        if self.x_values == NO_X {
            return self.x_values.clone();
        }
        let mut values = self.x_values.clone();
        values.extend(
            object_ids(targets)
                .into_iter()
                .map(|object_id| self.state.mana_value(object_id))
                .filter(|mana_value| *mana_value > MAX_TRIAL_X),
        );
        values
    }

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
    fn target_allowed(&self, index: usize, target: &SpellTarget) -> bool {
        check_targets_from(
            self.state,
            self.player,
            Some(self.source_id),
            slice::from_ref(&self.requirements[index].kinds),
            slice::from_ref(target),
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

    /// The targets of a trial that puts `target` in the requirement at
    /// `index`, with the first listed target of each other requirement.
    /// An action with a variable number of targets declares only as many
    /// as it needs to reach `index`, and fills the other requirements with
    /// listed targets not chosen yet, since CR 115.3 refuses a repeat.
    /// `None` when such an action has too few listed targets.
    fn aimed_at(&self, index: usize, target: &SpellTarget) -> Option<Vec<SpellTarget>> {
        let declared = self
            .fewest
            .map_or(self.requirements.len(), |fewest| fewest.max(index + 1))
            .min(self.requirements.len());
        let mut targets: Vec<SpellTarget> = Vec::with_capacity(declared);
        for (slot, requirement) in self.requirements[..declared].iter().enumerate() {
            if slot == index {
                targets.push(target.clone());
                continue;
            }
            let listed = &requirement.legal_targets;
            let filler = if self.fewest.is_some() {
                listed
                    .iter()
                    .find(|listed| *listed != target && !targets.contains(listed))
            } else {
                listed.first()
            };
            targets.push(filler?.clone());
        }
        self.relate(index, &mut targets);
        Some(targets)
    }

    /// CR 115.1: a target that an earlier target restricts is legal only
    /// with some choices of the earlier one. When the trial changes one of
    /// the two, the other becomes a listed target that goes with it, if
    /// there is one. An unlisted target keeps the first listed target.
    fn relate(&self, index: usize, targets: &mut [SpellTarget]) {
        for (slot, requirement) in self.requirements.iter().enumerate() {
            let Some(relation) = &requirement.relation else {
                continue;
            };
            let earlier_slot = relation.of_target;
            if slot >= targets.len() || earlier_slot >= targets.len() {
                continue;
            }
            if slot == index {
                let earlier = relation
                    .choices
                    .iter()
                    .find(|(_, related)| related.contains(&targets[slot]));
                if let Some((earlier, _)) = earlier {
                    targets[earlier_slot] = earlier.clone();
                }
            } else if let Some(related) = related_to(relation, &targets[earlier_slot]).first() {
                targets[slot] = related.clone();
            }
        }
    }

    /// CR 601.2c: every listed target is accepted, and every other player
    /// and object is refused. Each trial changes one target and keeps a
    /// listed target in each other requirement, as `aimed_at` picks. An
    /// action with X needs only one X that accepts a listed target or
    /// refuses an unlisted one.
    pub(super) fn check(&self, tally: &mut Tally) -> Vec<Disagreement> {
        let Some(base) = self
            .requirements
            .first()
            .and_then(|requirement| requirement.legal_targets.first())
            .and_then(|target| self.aimed_at(0, target))
        else {
            return vec![];
        };
        let (_, paid) = self.with_mana(&base, 0);
        let mut found = vec![];
        for (index, requirement) in self.requirements.iter().enumerate() {
            let candidates =
                candidate_targets(self.state, self.player, self.source_id, &requirement.kinds);
            for target in &requirement.legal_targets {
                tally.listed_targets += 1;
                let Some(targets) = self.aimed_at(index, target) else {
                    tally.unsettled += 1;
                    continue;
                };
                let mut filled = false;
                let mut refused = false;
                let mut unpaid = false;
                let mut unsettled = false;
                let mut accepted = false;
                for x in self.x_values_for(&targets) {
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
                } else if (refused && !unsettled) || !self.target_allowed(index, target) {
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
                let Some(targets) = self.aimed_at(index, target) else {
                    tally.unsettled_unlisted += 1;
                    continue;
                };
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
                let mut refused = false;
                for x in self.x_values_for(&targets) {
                    let verdict = match self.unlisted_at(scratch, &targets, x) {
                        Verdict::Unsettled => self.with_filled_pool(&targets, x),
                        verdict => verdict,
                    };
                    match verdict {
                        // The engine checks targets before it pays.
                        Verdict::Accepted | Verdict::Unpaid => {
                            accepted = true;
                            break;
                        }
                        Verdict::RefusedTarget => refused = true,
                        Verdict::Unsettled | Verdict::Refused(_) => {}
                    }
                }
                if !accepted && !refused {
                    tally.unsettled_unlisted += 1;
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

#[path = "target_count.rs"]
mod count;

#[cfg(test)]
#[path = "tests_target_count.rs"]
mod tests_target_count;
#[cfg(test)]
#[path = "tests_variable_targets.rs"]
mod tests_variable_targets;
