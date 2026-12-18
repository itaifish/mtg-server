use rand::seq::SliceRandom;
use rand::Rng;

use crate::engine::actions::legality::legal_targets_from;
use crate::engine::actions::pregame::revealable_opening_hand_cards;
use crate::engine::legal_actions::{for_player, LegalAction};
use crate::game::card::ObjectId;
use crate::game::casting::{CastChoice, CastRequest, CastWay};
use crate::game::effect::target_requirements;
use crate::game::stack::SpellTarget;
use crate::game::state::{
    AnswerContinuation, DecisionAnswer, DecisionKind, GameState, PendingDecision,
};
use crate::store::action::{GameAction, LoggedAction};

use super::{
    aims_at_nothing_but_the_caster, card_name, is_opposing, rejected, Bot, BotAction,
    AIM_AT_OPPONENT, FUSED_CHANCE, MANA_COST_CHANCE, RANDOM_ANSWER_ATTEMPTS, SELF_HARM_CHANCE,
    WISH_CHANCE,
};
use crate::soak::allosaurus::plan_answer;
use crate::soak::bot_locks::attack_locks;
use crate::soak::coverage::Line;
use crate::soak::decisions::{
    breaks_unstated_rule, creature_type_answer, is_wish, minimal_answer, random_answer,
    repeated_first_answer, submit, wish_answer,
};
use crate::soak::failure::{Failure, FailureKind};
use crate::soak::storm;

impl Bot {
    /// CR 103.6b: reveals one card that a player may reveal from the
    /// opening hand.
    pub(super) fn reveal_from_opening_hand(
        &mut self,
        state: &mut GameState,
    ) -> Result<Option<BotAction>, Failure> {
        for player in state.living_turn_order.clone() {
            let Some(&object_id) = revealable_opening_hand_cards(state, &player).first() else {
                continue;
            };
            let card = card_name(state, object_id);
            self.commit(state, &player, GameAction::RevealOpeningHand { object_id })
                .map_err(|error| rejected(&format!("revealing {card}"), &error))?;
            self.coverage.count(Line::OpeningHandReveal);
            return Ok(Some(BotAction::Reveal { player, card }));
        }
        Ok(None)
    }

    /// The choices the extended bot makes on purpose: every optional
    /// cost, and a mode of a split card that the opponent's board allows.
    pub(crate) fn cast_answer(
        &mut self,
        state: &GameState,
        decision: &PendingDecision,
    ) -> Option<DecisionAnswer> {
        let AnswerContinuation::Extended(crate::game::effect::extended::ExtendedAnswer::Cast {
            request,
            choice,
        }) = &decision.continuation.answer
        else {
            return None;
        };
        match choice {
            CastChoice::Way { ways } if self.style.plays_to_win() => {
                let normal = ways.iter().position(|way| *way == CastWay::Normal)?;
                let normal = u32::try_from(normal).ok()?;
                self.rng
                    .gen_bool(MANA_COST_CHANCE)
                    .then(|| DecisionAnswer::Modes(vec![normal]))
            }
            CastChoice::OptionalCosts { indexes } if !indexes.is_empty() => {
                let all: Vec<u32> = (0..u32::try_from(indexes.len()).unwrap_or(u32::MAX)).collect();
                Some(DecisionAnswer::Modes(all))
            }
            CastChoice::Modes => self.mode_answer(state, &decision.player_id, request.object_id),
            CastChoice::OfferedModes { offered } => {
                let Some(DecisionAnswer::Modes(modes)) =
                    self.mode_answer(state, &decision.player_id, request.object_id)
                else {
                    return None;
                };
                let positions = modes
                    .iter()
                    .filter_map(|mode| offered.iter().position(|index| index == mode))
                    .filter_map(|position| u32::try_from(position).ok())
                    .collect();
                Some(DecisionAnswer::Modes(positions))
            }
            CastChoice::ModeTargets => self.mode_targets_answer(state, decision, request),
            _ => None,
        }
    }

    /// The targets of the mode a cast is asking for, one for each
    /// requirement in printed order. A fused split card needs an artifact
    /// and an enchantment, so a random pair from the union of both lists is
    /// usually illegal.
    pub(super) fn mode_targets_answer(
        &mut self,
        state: &GameState,
        decision: &PendingDecision,
        request: &CastRequest,
    ) -> Option<DecisionAnswer> {
        let DecisionKind::ChooseObjects { legal, .. } = &decision.kind else {
            return None;
        };
        let casting = &state.objects.get(&request.object_id)?.definition.casting;
        let mode_index = *request.modes.as_ref()?.get(request.mode_targets.len())?;
        let mode = casting
            .modes
            .as_ref()?
            .options
            .get(usize::try_from(mode_index).ok()?)?;
        let effect = match &mode.effect {
            crate::game::casting::ModeEffect::Fixed(effect)
            | crate::game::casting::ModeEffect::PerTarget { effect, .. } => effect,
        };
        let requirements = target_requirements(effect);
        let mut chosen: Vec<SpellTarget> = vec![];
        for kinds in &requirements {
            let mut candidates: Vec<SpellTarget> =
                legal_targets_from(state, &decision.player_id, Some(request.object_id), kinds)
                    .into_iter()
                    .filter(|target| legal.contains(target))
                    .collect();
            let fresh: Vec<SpellTarget> = candidates
                .iter()
                .filter(|target| !chosen.contains(target))
                .cloned()
                .collect();
            if !fresh.is_empty() {
                candidates = fresh;
            }
            chosen.push(candidates.choose(&mut self.rng)?.clone());
        }
        Some(DecisionAnswer::Objects(chosen))
    }

    /// Picks a mode of a split card whose targets exist, and prefers the
    /// fused mode. `None` leaves the choice to chance.
    pub(super) fn mode_answer(
        &mut self,
        state: &GameState,
        player_id: &str,
        object_id: ObjectId,
    ) -> Option<DecisionAnswer> {
        let casting = &state.objects.get(&object_id)?.definition.casting;
        let modes = casting.modes.as_ref()?;
        if modes.min != modes.max || modes.min != 1 {
            return None;
        }
        let legal: Vec<u32> = modes
            .options
            .iter()
            .enumerate()
            .filter(|(_, mode)| {
                let effect = match &mode.effect {
                    crate::game::casting::ModeEffect::Fixed(effect)
                    | crate::game::casting::ModeEffect::PerTarget { effect, .. } => effect,
                };
                target_requirements(effect).iter().all(|kinds| {
                    !legal_targets_from(state, player_id, Some(object_id), kinds).is_empty()
                })
            })
            .filter_map(|(index, _)| u32::try_from(index).ok())
            .collect();
        let fused = casting
            .fused_mode
            .filter(|mode| legal.contains(mode))
            .filter(|_| self.rng.gen_bool(FUSED_CHANCE));
        let pick = fused.or_else(|| legal.choose(&mut self.rng).copied())?;
        Some(DecisionAnswer::Modes(vec![pick]))
    }

    /// The targets of a triggered ability, most of the time: as many of
    /// the opponent's objects and players as it takes, or no target when
    /// the only legal targets are permanents the player controls. `None`
    /// leaves the choice to chance.
    pub(crate) fn aimed_answer(
        &mut self,
        state: &GameState,
        decision: &PendingDecision,
    ) -> Option<DecisionAnswer> {
        let AnswerContinuation::TriggerTargets { .. } = decision.continuation.answer else {
            return None;
        };
        let DecisionKind::ChooseObjects {
            min,
            max,
            legal,
            allow_repeats: false,
            ..
        } = &decision.kind
        else {
            return None;
        };
        let player = &decision.player_id;
        let opposing: Vec<&SpellTarget> = legal
            .iter()
            .filter(|target| is_opposing(state, player, target))
            .collect();
        if opposing.is_empty() {
            let spares_the_player = *min == 0
                && aims_at_nothing_but_the_caster(state, player, legal)
                && !self.rng.gen_bool(SELF_HARM_CHANCE);
            return spares_the_player.then(|| DecisionAnswer::Objects(vec![]));
        }
        let count = usize::try_from(*max).unwrap_or(usize::MAX);
        let locks = attack_locks(state, player, &opposing);
        if locks.is_empty() && !self.rng.gen_bool(AIM_AT_OPPONENT) {
            return None;
        }
        let others: Vec<&SpellTarget> = opposing
            .iter()
            .copied()
            .filter(|target| !locks.contains(target))
            .collect();
        let picks = locks
            .iter()
            .copied()
            .take(count)
            .chain(
                others
                    .choose_multiple(&mut self.rng, count.saturating_sub(locks.len()))
                    .copied(),
            )
            .cloned()
            .collect();
        Some(DecisionAnswer::Objects(picks))
    }

    pub(super) fn answer(&mut self, state: &mut GameState) -> Result<BotAction, Failure> {
        let Some(decision) = state.pending_decision.clone() else {
            return Err(Failure::new(FailureKind::DecisionRejected, "no decision"));
        };
        let player = decision.player_id.clone();
        if !for_player(state, &player).contains(&LegalAction::MakeChoice) {
            return Err(Failure::new(
                FailureKind::ListedActionRejected,
                format!(
                    "{player} must answer {:?} and has no choice action",
                    decision.kind
                ),
            ));
        }
        let wish = is_wish(&decision);
        let mut answers: Vec<DecisionAnswer> = vec![];
        if self.style.is_extended() {
            answers.extend(creature_type_answer(&decision));
            answers.extend(plan_answer(state, &decision));
            if wish && self.rng.gen_bool(WISH_CHANCE) {
                answers.extend(wish_answer(&mut self.rng, &decision));
            }
            answers.extend(storm::wish_answer(&decision));
            answers.extend(storm::splice_answer(&decision));
            if let Some(choice) = self.cast_answer(state, &decision) {
                answers.push(choice);
            }
        }
        if self.style.plays_to_win() {
            answers.extend(self.aimed_answer(state, &decision));
        }
        answers
            .extend((0..RANDOM_ANSWER_ATTEMPTS).map(|_| random_answer(&mut self.rng, &decision)));
        answers.extend(minimal_answer(&decision));
        answers.extend(repeated_first_answer(&decision));
        let mut refusals: Vec<String> = vec![];
        let mut unexpected_refusals: Vec<String> = vec![];
        for answer in answers {
            let mut trial = state.clone();
            match submit(&mut trial, &decision, answer.clone()) {
                Ok(()) => {
                    if wish {
                        self.coverage.observe_wish(state, &answer);
                    }
                    *state = trial;
                    self.log.push(LoggedAction::new(
                        player.as_str(),
                        GameAction::MakeChoice {
                            answer: answer.clone(),
                        },
                    ));
                    if let Some(refusal) = unexpected_refusals.first() {
                        self.anomalies.push(format!(
                            "{:?} refused an in-bounds answer: {refusal}",
                            decision.kind
                        ));
                    }
                    return Ok(BotAction::Answer { player, answer });
                }
                Err(error) => {
                    let refusal = format!("{answer:?}: {error}");
                    if !breaks_unstated_rule(&error) {
                        unexpected_refusals.push(refusal.clone());
                    }
                    refusals.push(refusal);
                }
            }
        }
        Err(Failure::new(
            FailureKind::DecisionRejected,
            format!(
                "{} ({:?}) refused every answer: {refusals:?}",
                decision.prompt, decision.kind
            ),
        ))
    }
}
