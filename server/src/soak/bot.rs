use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use rand::seq::SliceRandom;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use crate::engine::actions::legality::{legal_targets_from, target_choices};
use crate::engine::actions::pregame::revealable_opening_hand_cards;
use crate::engine::actions::ActionError;
use crate::engine::legal_actions::{for_player, target_kinds_of, LegalAction, TargetedCost};
use crate::game::ability::AbilityCost;
use crate::game::card::ObjectId;
use crate::game::casting::{CastChoice, CastRequest, CastWay};
use crate::game::effect::extended::ExtendedTargetKind;
use crate::game::effect::{target_requirements, ControllerFilter, TargetKind};
use crate::game::mana::{ManaCost, SymbolPayment};
use crate::game::phases_and_steps::Phase;
use crate::game::stack::SpellTarget;
use crate::game::state::{
    AnswerContinuation, AttackTarget, DecisionAnswer, DecisionKind, GameState, GameStatus,
    PendingDecision,
};
use crate::store::action::{GameAction, LoggedAction};

use super::allosaurus::{holds_back, plan_answer};
use super::announced_costs::{named_payment, AnnouncedCost};
use super::bot_locks::{attack_locks, holds_cards_for_bridge, lock_helps};
use super::combat::{attack, block};
use super::coverage::{Coverage, Line};
use super::decisions::{
    breaks_unstated_rule, creature_type_answer, is_wish, minimal_answer, random_answer,
    repeated_first_answer, submit, wish_answer,
};
use super::failure::{Failure, FailureKind};
use super::mana::{
    is_payment_refusal, mana_sources, mana_sources_for_spell, payment_with_x, survivable_sources,
    tapping_order, with_x_paid, ManaSource,
};
use super::modal_sources::protect_modal_targets;
use super::pregame;
use super::related_targets::{follows_the_caster, legal_after, restricts_a_later_target};
use super::spectacle::spectacle_cast;
use super::style::Style;
use super::sweepers::hits_every_side;

/// Mixed into the game seed so the bot and the shuffles draw from
/// different streams.
const BOT_STREAM: u64 = 0x05EE_DB07;
/// A spell that is not cast in a main phase is an instant or has flash.
const INSTANT_CHANCE: f64 = 0.25;
const ABILITY_CHANCE: f64 = 0.5;
/// Goblin Bombardment and similar abilities can be activated without limit.
const MAX_ACTIVATIONS_PER_TURN: u32 = 3;
const RANDOM_ANSWER_ATTEMPTS: usize = 8;
/// Most spells and abilities hurt their target, so the bot aims at the
/// opponent's side this often when it can. Random aim makes Goblin
/// Bombardment shoot its controller and stalls the game.
const AIM_AT_OPPONENT: f64 = 0.9;
/// The extended bot takes a card with Karn's wish this often. A random
/// answer takes none half of the time.
const WISH_CHANCE: f64 = 0.9;
/// The extended bot casts both halves of a split card, when it can, this
/// often rather than one half.
const FUSED_CHANCE: f64 = 0.75;

/// The purposeful bot casts a spell this often when its targets are all
/// permanents the bot controls, or when it hits the creatures of every
/// player and the bot controls at least as many as its opponents. Most
/// spells hurt their targets.
const SELF_HARM_CHANCE: f64 = 0.1;
/// The purposeful bot considers an ability that sacrifices another
/// permanent this often. Claws of Gix otherwise eats the lands of its
/// controller.
const SACRIFICE_ABILITY_CHANCE: f64 = 0.1;
/// The purposeful bot pays the mana cost this often when a spell also has
/// an alternative cost. An evoked Solitude never attacks.
const MANA_COST_CHANCE: f64 = 0.75;

/// One engine action the bot took.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum BotAction {
    Pregame(String),
    Reveal {
        player: String,
        card: String,
    },
    Answer {
        player: String,
        answer: DecisionAnswer,
    },
    PlayLand {
        player: String,
        card: String,
    },
    Cast {
        player: String,
        card: String,
        taps: usize,
    },
    Activate {
        player: String,
        card: String,
        ability_index: usize,
    },
    Attack {
        player: String,
        attackers: usize,
    },
    Block {
        player: String,
        blockers: usize,
    },
    Pass {
        player: String,
    },
}

/// Something odd that is not a failure: a listed action the bot could not
/// use, or an in-bounds answer the engine refused when another was accepted.
pub(crate) type Anomaly = String;

pub(crate) struct Bot {
    rng: ChaCha8Rng,
    style: Style,
    activations: BTreeMap<(u32, ObjectId, usize), u32>,
    /// Spells whose cast opened a decision this turn. A cast that cannot be
    /// paid after its choices goes back to the hand, and casting it again
    /// would loop.
    asked: BTreeSet<(u32, ObjectId)>,
    pub(crate) anomalies: Vec<Anomaly>,
    pub(crate) coverage: Coverage,
    /// Every action the bot applied to the game, in order, as the server
    /// logs them.
    pub(crate) log: Vec<LoggedAction>,
}

fn rejected(action: &str, error: &ActionError) -> Failure {
    Failure::new(
        FailureKind::ListedActionRejected,
        format!("{action}: {error}"),
    )
}

fn card_name(state: &GameState, object_id: ObjectId) -> String {
    state
        .objects
        .get(&object_id)
        .map(|card| card.definition.name.clone())
        .unwrap_or_else(|| object_id.to_string())
}

fn is_main_phase(state: &GameState) -> bool {
    matches!(state.phase, Phase::PrecombatMain | Phase::PostcombatMain)
}

/// Builds the action that `attempt_with_mana` runs after tapping.
type Attempt<'a> = dyn Fn(&GameState) -> GameAction + 'a;

/// CR 601.2c: a spell that takes up to N targets can be cast with none,
/// such as Force of Vigor with no artifact or enchantment to destroy. Its
/// targeted effects then do nothing, so a bot does not cast it.
pub(super) fn is_aimless(requirements: &[Vec<TargetKind>], targets: &[SpellTarget]) -> bool {
    targets.is_empty() && !requirements.is_empty()
}

/// A legal cast: the spell, its target requirements, its cost, and the
/// lower cost that only some targets give (CR 601.2f).
type SpellOption = (ObjectId, TargetSlots, ManaCost, Option<TargetedCost>);

/// The kinds of each target, and the fewest of them the action takes when
/// it takes a variable number (CR 601.2c).
type TargetSlots = (Vec<Vec<TargetKind>>, Option<usize>);

/// A legal activated ability and whether it is a loyalty ability.
type AbilityOption = (
    ObjectId,
    usize,
    TargetSlots,
    ManaCost,
    Vec<AbilityCost>,
    bool,
);

impl Bot {
    pub(crate) fn new(seed: u64, style: Style) -> Self {
        Self {
            rng: ChaCha8Rng::seed_from_u64(seed ^ BOT_STREAM),
            style,
            activations: BTreeMap::new(),
            asked: BTreeSet::new(),
            anomalies: vec![],
            coverage: Coverage::default(),
            log: vec![],
        }
    }

    fn commit(
        &mut self,
        state: &mut GameState,
        player: &str,
        action: GameAction,
    ) -> Result<(), ActionError> {
        action.apply(state, player)?;
        self.log.push(LoggedAction::new(player, action));
        Ok(())
    }

    /// Takes one engine action. `Ok(None)` means nobody could act.
    pub(crate) fn step(&mut self, state: &mut GameState) -> Result<Option<BotAction>, Failure> {
        let action = match state.status {
            GameStatus::WaitingForPlayers
            | GameStatus::ChoosingPlayOrder
            | GameStatus::ResolvingMulligans => {
                pregame::step(&mut self.rng, state).map(|action| action.map(BotAction::Pregame))
            }
            GameStatus::InProgress => self.play(state),
            GameStatus::Finished => Ok(None),
        }?;
        self.coverage.observe_stack(state);
        Ok(action)
    }

    fn play(&mut self, state: &mut GameState) -> Result<Option<BotAction>, Failure> {
        if state.pending_decision.is_some() {
            return self.answer(state).map(Some);
        }
        if self.style.is_extended() {
            if let Some(action) = self.reveal_from_opening_hand(state)? {
                return Ok(Some(action));
            }
        }
        for player in state.living_turn_order.clone() {
            if for_player(state, &player)
                .iter()
                .any(|action| matches!(action, LegalAction::DeclareBlockers { .. }))
            {
                let (blockers, action) = block(&mut self.rng, state, &player)
                    .map_err(|error| rejected("declaring no blockers", &error))?;
                self.log.push(LoggedAction::new(player.as_str(), action));
                return Ok(Some(BotAction::Block { player, blockers }));
            }
        }
        let player = state.priority_player().id.clone();
        let actions = for_player(state, &player);
        // CR 508.1d: a player whose creatures must attack has no pass
        // action, but still acts.
        let must_attack = actions
            .iter()
            .any(|action| matches!(action, LegalAction::DeclareAttackers { .. }));
        if !actions.contains(&LegalAction::PassPriority) && !must_attack {
            return Ok(None);
        }
        self.act_with_priority(state, &player, &actions).map(Some)
    }

    /// CR 103.6b: reveals one card that a player may reveal from the
    /// opening hand.
    fn reveal_from_opening_hand(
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
    fn mode_targets_answer(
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
    fn mode_answer(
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

    fn answer(&mut self, state: &mut GameState) -> Result<BotAction, Failure> {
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
            answers.extend(super::storm::wish_answer(&decision));
            answers.extend(super::storm::splice_answer(&decision));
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

    fn act_with_priority(
        &mut self,
        state: &mut GameState,
        player: &str,
        actions: &[LegalAction],
    ) -> Result<BotAction, Failure> {
        let sorcery_speed =
            is_main_phase(state) && state.active_player().id == player && state.stack.is_empty();
        let holds_cards = self.style.plays_to_win() && holds_cards_for_bridge(state, player);
        if sorcery_speed {
            if let Some(action) = self.play_a_land(state, player, actions)? {
                return Ok(action);
            }
            if !holds_cards {
                if let Some(action) = self.cast_a_spell(state, player, actions, true)? {
                    return Ok(action);
                }
            }
        } else if !holds_cards && self.rng.gen_bool(INSTANT_CHANCE) {
            if let Some(action) = self.cast_a_spell(state, player, actions, false)? {
                return Ok(action);
            }
        }
        if self.rng.gen_bool(ABILITY_CHANCE) {
            if let Some(action) = self.activate_an_ability(state, player, actions)? {
                return Ok(action);
            }
        }
        let attack_targets = actions.iter().find_map(|action| match action {
            LegalAction::DeclareAttackers { attack_targets, .. } => Some(attack_targets.clone()),
            _ => None,
        });
        if let Some(targets) = attack_targets {
            return self.declare_attack(state, player, &targets);
        }
        self.commit(state, player, GameAction::PassPriority)
            .map_err(|error| rejected("passing priority", &error))?;
        Ok(BotAction::Pass {
            player: player.to_string(),
        })
    }

    fn declare_attack(
        &mut self,
        state: &mut GameState,
        player: &str,
        targets: &[AttackTarget],
    ) -> Result<BotAction, Failure> {
        let press = self.style.plays_to_win();
        let (attackers, action) = attack(&mut self.rng, state, player, targets, press)
            .map_err(|error| rejected("declaring no attackers", &error))?;
        self.log.push(LoggedAction::new(player, action));
        Ok(BotAction::Attack {
            player: player.to_string(),
            attackers,
        })
    }

    fn play_a_land(
        &mut self,
        state: &mut GameState,
        player: &str,
        actions: &[LegalAction],
    ) -> Result<Option<BotAction>, Failure> {
        let lands: Vec<ObjectId> = actions
            .iter()
            .filter_map(|action| match action {
                LegalAction::PlayLand { object_id } => Some(*object_id),
                _ => None,
            })
            .collect();
        let Some(&land) = lands.choose(&mut self.rng) else {
            return Ok(None);
        };
        let card = card_name(state, land);
        self.commit(state, player, GameAction::PlayLand { object_id: land })
            .map_err(|error| rejected(&format!("playing {card}"), &error))?;
        self.coverage.played.insert(card.clone());
        Ok(Some(BotAction::PlayLand {
            player: player.to_string(),
            card,
        }))
    }

    /// At sorcery speed, the most expensive spell the bot can pay for.
    /// Otherwise one random spell.
    fn cast_a_spell(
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
                .any(|(object_id, ..)| super::storm::is_storm_spell(state, *object_id))
            {
                // CR 702.40a: cast the mana spells and the cost reducers
                // before the storm spell, so it copies for each of them.
                spells.sort_by_key(|(object_id, _, cost, _)| {
                    (
                        super::storm::cast_order(state, *object_id),
                        cost.mana_value(),
                    )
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
                    super::storm::splice_plan(state, player, object_id, &cost)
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

    fn activate_an_ability(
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
    fn attempt_with_mana(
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
    pub(super) fn choose_targets(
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

/// Whether the targets are all permanents the player controls although a
/// requirement takes a permanent of any player, or a target follows the
/// player as an earlier target (CR 115.1). Equip and other targets "you
/// control" help the player and do not count.
pub(super) fn harms_the_caster(
    state: &GameState,
    player: &str,
    requirements: &[Vec<TargetKind>],
    targets: &[SpellTarget],
) -> bool {
    let takes_any_side = requirements.iter().flatten().any(|kind| {
        !matches!(
            kind,
            TargetKind::Extended(ExtendedTargetKind::Restricted {
                controller: ControllerFilter::You,
                ..
            })
        )
    });
    takes_any_side
        && (aims_at_nothing_but_the_caster(state, player, targets)
            || follows_the_caster(player, requirements, targets))
}

/// Whether there are targets and each is a permanent the player controls.
fn aims_at_nothing_but_the_caster(
    state: &GameState,
    player: &str,
    targets: &[SpellTarget],
) -> bool {
    !targets.is_empty()
        && targets.iter().all(|target| match target {
            SpellTarget::Player(_) => false,
            SpellTarget::Object(id) => {
                state.battlefield.contains(id)
                    && state
                        .objects
                        .get(id)
                        .is_some_and(|card| card.controller() == player)
            }
        })
}

fn creatures_of(state: &GameState, is_counted: impl Fn(&str) -> bool) -> usize {
    state
        .battlefield
        .iter()
        .filter(|id| {
            state
                .objects
                .get(id)
                .is_some_and(|card| is_counted(card.controller()))
                && state
                    .effective_card(**id)
                    .is_some_and(|card| card.is_creature())
        })
        .count()
}

/// Whether the spell hits the creatures of every player while the caster
/// controls creatures, and at least as many as the opponents.
fn sweeps_the_caster(state: &GameState, player: &str, object_id: ObjectId) -> bool {
    let hits_every_side = state
        .objects
        .get(&object_id)
        .is_some_and(|card| hits_every_side(&card.definition));
    let mine = creatures_of(state, |controller| controller == player);
    hits_every_side && mine > 0 && mine >= creatures_of(state, |controller| controller != player)
}

fn is_opposing(state: &GameState, player: &str, target: &SpellTarget) -> bool {
    match target {
        SpellTarget::Player(id) => id != player,
        SpellTarget::Object(id) => state
            .objects
            .get(id)
            .is_some_and(|card| card.controller() != player),
    }
}

/// A source that is the spell, the ability's source or a target would be
/// tapped or sacrificed out from under the action.
fn sources_apart_from(
    sources: &[ManaSource],
    object_id: ObjectId,
    targets: &[SpellTarget],
) -> Vec<ManaSource> {
    sources
        .iter()
        .filter(|source| {
            source.object_id != object_id
                && !targets.contains(&SpellTarget::Object(source.object_id))
        })
        .cloned()
        .collect()
}

/// The bot pays every optional cost, so it taps for the base cost and
/// every optional cost together.
fn cost_with_optional_costs(state: &GameState, object_id: ObjectId, base: &ManaCost) -> ManaCost {
    let mut cost = base.clone();
    if let Some(casting) = state
        .objects
        .get(&object_id)
        .map(|card| &card.definition.casting)
    {
        for optional in &casting.additional_costs {
            if optional.optional {
                if let Some(mana) = &optional.mana {
                    cost.symbols.extend(mana.symbols.iter().copied());
                }
            }
        }
    }
    cost
}

fn targets_of(request: &CastRequest) -> Vec<SpellTarget> {
    request.targets.clone().unwrap_or_default()
}

fn describe(state: &GameState, targets: &[SpellTarget]) -> String {
    let names: Vec<String> = targets
        .iter()
        .map(|target| match target {
            SpellTarget::Player(player) => player.clone(),
            SpellTarget::Object(object_id) => card_name(state, *object_id),
        })
        .collect();
    format!("{names:?}")
}

fn sacrifices_another_permanent(costs: &[AbilityCost]) -> bool {
    costs
        .iter()
        .any(|cost| matches!(cost, AbilityCost::Sacrifice { .. }))
}

fn mana_cost_of(costs: &[AbilityCost]) -> ManaCost {
    ManaCost {
        symbols: costs
            .iter()
            .filter_map(|cost| match cost {
                AbilityCost::Mana(cost) => Some(cost.symbols.clone()),
                _ => None,
            })
            .flatten()
            .collect(),
    }
}

fn x_for_targets(state: &GameState, targets: &[SpellTarget]) -> u32 {
    targets
        .iter()
        .filter_map(|target| match target {
            SpellTarget::Object(object_id) => Some(state.mana_value(*object_id)),
            SpellTarget::Player(_) => None,
        })
        .max()
        .unwrap_or_default()
}
