use std::cmp::Reverse;

use rand::seq::SliceRandom;
use rand::Rng;

use crate::engine::actions::legality::target_choices;
use crate::engine::legal_actions::{for_player, target_kinds_of, LegalAction};
use crate::game::ability::AbilityCost;
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::effect::TargetKind;
use crate::game::mana::{ManaCost, SymbolPayment};
use crate::game::stack::SpellTarget;
use crate::game::state::GameState;
use crate::store::action::{GameAction, LoggedAction};

use super::{
    card_name, cost_with_optional_costs, describe, harms_the_caster, is_aimless, is_opposing,
    mana_cost_of, rejected, sacrifices_another_permanent, sources_apart_from, sweeps_the_caster,
    targets_of, x_for_targets, AbilityOption, Attempt, Bot, BotAction, SpellOption,
    AIM_AT_OPPONENT, MAX_ACTIVATIONS_PER_TURN, SACRIFICE_ABILITY_CHANCE, SELF_HARM_CHANCE,
};
use crate::soak::allosaurus::holds_back;
use crate::soak::announced_costs::{named_payment, AnnouncedCost};
use crate::soak::bot_locks::{attack_locks, lock_helps};
use crate::soak::coverage::Line;
use crate::soak::failure::Failure;
use crate::soak::mana::{
    is_payment_refusal, mana_sources, mana_sources_for_spell, payment_with_x, survivable_sources,
    tapping_order, with_x_paid, ManaSource,
};
use crate::soak::modal_sources::protect_modal_targets;
use crate::soak::related_targets::{legal_after, restricts_a_later_target};
use crate::soak::spectacle::spectacle_cast;
use crate::soak::storm;

impl Bot {
    /// At sorcery speed, the most expensive spell the bot can pay for.
    /// Otherwise one random spell.
    pub(super) fn cast_a_spell(
        &mut self,
        state: &mut GameState,
        player: &str,
        actions: &[LegalAction],
        most_expensive_first: bool,
    ) -> Result<Option<BotAction>, Failure> {
        let mut spells: Vec<SpellOption> = actions
            .iter()
            .filter_map(|action| match action {
                LegalAction::CastSpell {
                    object_id,
                    target_requirements,
                    fewest_targets,
                    mana_cost,
                    targeted_cost,
                    ..
                } => Some((
                    *object_id,
                    (target_kinds_of(target_requirements), *fewest_targets),
                    mana_cost.clone(),
                    targeted_cost.clone(),
                )),
                _ => None,
            })
            .filter(|(object_id, ..)| !self.asked.contains(&(state.turn_number, *object_id)))
            .collect();
        spells.shuffle(&mut self.rng);
        if most_expensive_first {
            if spells
                .iter()
                .any(|(object_id, ..)| storm::is_storm_spell(state, *object_id))
            {
                // CR 702.40a: cast the mana spells and the cost reducers
                // before the storm spell, so it copies for each of them.
                spells.sort_by_key(|(object_id, _, cost, _)| {
                    (storm::cast_order(state, *object_id), cost.mana_value())
                });
            } else {
                spells.sort_by_key(|(_, _, cost, _)| Reverse(cost.mana_value()));
            }
        } else {
            spells.truncate(1);
        }
        for (object_id, (requirements, fewest), cost, targeted_cost) in spells {
            let purpose = state.spell_purpose(object_id);
            let sources =
                survivable_sources(state, player, mana_sources_for_spell(actions, &purpose));
            if self.style.is_extended() && holds_back(state, player, object_id) {
                continue;
            }
            if self.style.plays_to_win() && !lock_helps(state, player, object_id) {
                continue;
            }
            let card = card_name(state, object_id);
            let Some(targets) =
                self.choose_targets(state, player, object_id, (&requirements, fewest))
            else {
                self.anomalies
                    .push(format!("{card} was listed with no legal target"));
                continue;
            };
            if is_aimless(&requirements, &targets) {
                continue;
            }
            if self.style.plays_to_win()
                && (harms_the_caster(state, player, &requirements, &targets)
                    || sweeps_the_caster(state, player, object_id))
                && !self.rng.gen_bool(SELF_HARM_CHANCE)
            {
                continue;
            }
            let sources = sources_apart_from(&sources, object_id, &targets);
            let sources = protect_modal_targets(state, player, object_id, sources);
            // CR 601.2f: a spell can cost less for the targets chosen. The
            // engine lists the total of an optional cost for the cost that
            // is not lowered, so a lowered cast announces none.
            let lowered = targeted_cost
                .filter(|lower| targets.iter().any(|target| lower.targets.contains(target)));
            let announced = if self.style.is_extended() && lowered.is_none() {
                AnnouncedCost::draw(&mut self.rng, state, player, object_id)
            } else {
                None
            };
            let cost = lowered.map_or(cost, |lower| lower.mana_cost);
            let cost = if self.style.is_extended() {
                cost_with_optional_costs(state, object_id, &cost)
            } else {
                cost
            };
            let (way, cost) = match spectacle_cast(state, actions, object_id) {
                Some((way, cost)) => (Some(way), cost),
                None => (None, cost),
            };
            let request = CastRequest {
                object_id,
                targets: Some(targets),
                way,
                ..Default::default()
            };
            let mut attempts = vec![];
            if self.style.plays_to_win() {
                if let Some((spliced, with_splice)) =
                    storm::splice_plan(state, player, object_id, &cost)
                {
                    let spliced_request = CastRequest {
                        spliced: Some(spliced),
                        ..request.clone()
                    };
                    attempts.push((spliced_request, with_splice, false));
                }
            }
            if let Some(announced) = announced {
                attempts.push((
                    announced.request(&request),
                    announced.total,
                    announced.names_payment,
                ));
            }
            attempts.push((request, cost, false));
            for (request, cost, names_payment) in attempts {
                let cast = |trial: &GameState| {
                    let mut request = request.clone();
                    if names_payment {
                        request.payment = Some(named_payment(trial, player, &cost));
                    }
                    GameAction::CastSpell {
                        request: Box::new(request),
                        hold_priority: true,
                    }
                };
                let taps = self.attempt_with_mana(
                    state,
                    player,
                    &format!(
                        "casting {card} at {}",
                        describe(state, &targets_of(&request))
                    ),
                    &cost,
                    &tapping_order(&sources, &cost),
                    &cast,
                )?;
                if let Some(taps) = taps {
                    if state.pending_decision.is_some() {
                        self.asked.insert((state.turn_number, object_id));
                    }
                    if request.optional_costs.is_some() {
                        self.coverage.count(Line::AnnouncedCost);
                    }
                    if names_payment {
                        self.coverage.count(Line::AnnouncedCostNamedPayment);
                    }
                    return Ok(Some(BotAction::Cast {
                        player: player.to_string(),
                        card,
                        taps,
                    }));
                }
            }
        }
        Ok(None)
    }

    pub(super) fn activate_an_ability(
        &mut self,
        state: &mut GameState,
        player: &str,
        actions: &[LegalAction],
    ) -> Result<Option<BotAction>, Failure> {
        let turn = state.turn_number;
        let mut abilities: Vec<AbilityOption> = actions
            .iter()
            .filter_map(|action| match action {
                LegalAction::ActivateAbility {
                    object_id,
                    ability_index,
                    target_requirements,
                    fewest_targets,
                    costs,
                    ..
                } => Some((
                    *object_id,
                    *ability_index,
                    (target_kinds_of(target_requirements), *fewest_targets),
                    mana_cost_of(costs),
                    costs.clone(),
                    costs
                        .iter()
                        .any(|cost| matches!(cost, AbilityCost::Loyalty(_))),
                )),
                _ => None,
            })
            .filter(|(object_id, index, _, _, _, _)| {
                self.activations
                    .get(&(turn, *object_id, *index))
                    .is_none_or(|count| *count < MAX_ACTIVATIONS_PER_TURN)
            })
            .collect();
        if self.style.plays_to_win() {
            abilities.retain(|(_, _, _, _, costs, _)| {
                !sacrifices_another_permanent(costs) || self.rng.gen_bool(SACRIFICE_ABILITY_CHANCE)
            });
        }
        abilities.shuffle(&mut self.rng);
        for (object_id, ability_index, (requirements, fewest), cost, raw_costs, is_loyalty) in
            abilities
        {
            // An earlier activation in this loop may have changed the
            // board. Do not use the copy of the action list from before it.
            let still_listed = for_player(state, player).iter().any(|action| {
                matches!(
                    action,
                    LegalAction::ActivateAbility {
                        object_id: listed,
                        ability_index: listed_index,
                        ..
                    } if *listed == object_id && *listed_index == ability_index
                )
            });
            if !still_listed {
                continue;
            }
            let card = card_name(state, object_id);
            let Some(targets) =
                self.choose_targets(state, player, object_id, (&requirements, fewest))
            else {
                self.anomalies.push(format!(
                    "ability {ability_index} of {card} was listed with no legal target"
                ));
                continue;
            };
            if self.style.plays_to_win()
                && harms_the_caster(state, player, &requirements, &targets)
                && !self.rng.gen_bool(SELF_HARM_CHANCE)
            {
                continue;
            }
            let mut sources = sources_apart_from(
                &survivable_sources(state, player, mana_sources(actions)),
                object_id,
                &targets,
            );
            // CR 702.49a: the cost returns one of the unblocked attackers,
            // so none of them can pay the mana of the same ability.
            if raw_costs
                .iter()
                .any(|cost| matches!(cost, AbilityCost::ReturnUnblockedAttacker))
            {
                let unblocked = state.unblocked_attackers_of(player);
                sources.retain(|source| !unblocked.contains(&source.object_id));
            }
            let x = x_for_targets(state, &targets);
            let printed_cost = cost.clone();
            let cost = with_x_paid(&cost, x);
            let activate = |trial: &GameState| {
                let pool = trial
                    .get_player(player)
                    .map(|player| player.mana_pool.clone())
                    .unwrap_or_default();
                let payment: Vec<SymbolPayment> = payment_with_x(&pool, &printed_cost, x)
                    .into_iter()
                    .map(|paid_with| SymbolPayment { paid_with })
                    .collect();
                GameAction::ActivateAbility {
                    object_id,
                    ability_index,
                    targets: targets.clone(),
                    payment,
                    hold_priority: true,
                }
            };
            let taps = self.attempt_with_mana(
                state,
                player,
                &format!(
                    "activating ability {ability_index} of {card} at {}",
                    describe(state, &targets)
                ),
                &cost,
                &tapping_order(&sources, &cost),
                &activate,
            )?;
            if taps.is_some() {
                *self
                    .activations
                    .entry((turn, object_id, ability_index))
                    .or_default() += 1;
                self.coverage.activated.insert(card.clone());
                self.coverage.observe_plot(state, object_id);
                if is_loyalty {
                    self.coverage.count(Line::LoyaltyAbility);
                }
                return Ok(Some(BotAction::Activate {
                    player: player.to_string(),
                    card,
                    ability_index,
                }));
            }
        }
        Ok(None)
    }

    /// Tries `attempt` after tapping the first 0, 1, 2, ... sources, each
    /// time on a copy of the game. Returns how many sources were tapped, or
    /// `None` when no amount of mana paid. A cast with a mana cost that opens
    /// a decision is kept only once every source is tapped, so the decision
    /// can spend it.
    ///
    /// The engine lists spells and abilities without checking the mana, so
    /// only a refusal on the first try with nothing tapped, or a refusal of a
    /// listed mana ability, is the engine's fault. A later refusal can come
    /// from tapping, such as a land that needs to be untapped to pay a cost.
    pub(super) fn attempt_with_mana(
        &mut self,
        state: &mut GameState,
        player: &str,
        label: &str,
        cost: &ManaCost,
        taps: &[ManaSource],
        attempt: &Attempt,
    ) -> Result<Option<usize>, Failure> {
        let needs_mana = !cost.symbols.is_empty();
        for count in 0..=taps.len() {
            let mut trial = state.clone();
            let mut trial_log = vec![];
            for source in &taps[..count] {
                let tap = GameAction::ActivateManaAbility {
                    object_id: source.object_id,
                    ability_index: source.ability_index,
                    chosen_permanent: None,
                    paying_for: None,
                };
                tap.apply(&mut trial, player).map_err(|error| {
                    rejected(
                        &format!("tapping {} for {label}", card_name(state, source.object_id)),
                        &error,
                    )
                })?;
                trial_log.push(LoggedAction::new(player, tap));
                // Two sources that each cost life can be lethal together.
                if !trial
                    .living_turn_order
                    .iter()
                    .any(|living| living == player)
                {
                    return Ok(None);
                }
            }
            let action = attempt(&trial);
            match action.apply(&mut trial, player) {
                Ok(())
                    if trial.pending_decision.is_none() || !needs_mana || count == taps.len() =>
                {
                    for source in &taps[..count] {
                        self.coverage.activated(state, source.object_id);
                    }
                    *state = trial;
                    self.log.extend(trial_log);
                    self.log.push(LoggedAction::new(player, action));
                    return Ok(Some(count));
                }
                Ok(()) => {}
                Err(error) if is_payment_refusal(&error) => {}
                Err(error) if count == 0 => return Err(rejected(label, &error)),
                Err(error) => {
                    self.anomalies
                        .push(format!("{label} after tapping {count}: {error}"));
                    return Ok(None);
                }
            }
        }
        Ok(None)
    }

    /// A legal target for each requirement, different from the targets
    /// already chosen where possible, and on the opponent's side most of the
    /// time. A bot that plays to win aims at a permanent that stops its
    /// creatures from attacking. `None` when a requirement has no legal
    /// target. An action with a fewest stops at the first requirement with
    /// no different target once it has that many, since CR 115.3 refuses a
    /// repeat.
    pub(in crate::soak) fn choose_targets(
        &mut self,
        state: &GameState,
        player: &str,
        source: ObjectId,
        (requirements, fewest): (&[Vec<TargetKind>], Option<usize>),
    ) -> Option<Vec<SpellTarget>> {
        let mut chosen: Vec<SpellTarget> = vec![];
        let choices = target_choices(state, (player, Some(source)), requirements, fewest);
        for (index, target) in choices.iter().enumerate() {
            let legal = legal_after(target, &chosen);
            let fresh: Vec<&SpellTarget> = legal
                .iter()
                .filter(|target| !chosen.contains(target))
                .collect();
            if fresh.is_empty() && fewest.is_some_and(|fewest| chosen.len() >= fewest) {
                break;
            }
            let candidates = if fresh.is_empty() {
                legal.iter().collect()
            } else {
                fresh
            };
            let opposing: Vec<&SpellTarget> = candidates
                .iter()
                .copied()
                .filter(|target| is_opposing(state, player, target))
                .collect();
            let locks = if self.style.plays_to_win() {
                attack_locks(state, player, &opposing)
            } else {
                vec![]
            };
            let aims_at_opponent = !opposing.is_empty()
                && (restricts_a_later_target(&choices, index)
                    || self.rng.gen_bool(AIM_AT_OPPONENT));
            let pool = if !locks.is_empty() {
                locks
            } else if aims_at_opponent {
                opposing
            } else {
                candidates
            };
            chosen.push((*pool.choose(&mut self.rng)?).clone());
        }
        Some(chosen)
    }
}
