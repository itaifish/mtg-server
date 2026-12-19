use std::collections::{BTreeMap, BTreeSet};

use rand::seq::SliceRandom;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use crate::action::{GameAction, LoggedAction};
use crate::engine::actions::ActionError;
use crate::engine::legal_actions::{for_player, LegalAction, TargetedCost};
use crate::game::ability::AbilityCost;
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::effect::extended::ExtendedTargetKind;
use crate::game::effect::{ControllerFilter, TargetKind};
use crate::game::mana::ManaCost;
use crate::game::phases_and_steps::Phase;
use crate::game::stack::SpellTarget;
use crate::game::state::{AttackTarget, DecisionAnswer, GameState, GameStatus};

use super::bot_locks::holds_cards_for_bridge;
use super::combat::{attack, block};
use super::coverage::Coverage;
use super::failure::{Failure, FailureKind};
use super::mana::ManaSource;
use super::pregame;
use super::related_targets::follows_the_caster;
use super::style::Style;
use super::sweepers::hits_every_side;

mod answers;
mod casting;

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
pub enum BotAction {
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

pub struct Bot {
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
    pub fn new(seed: u64, style: Style) -> Self {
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

    /// Every engine action the bot applied to the game, in order, with the
    /// player who took it.
    pub fn log(&self) -> &[LoggedAction] {
        &self.log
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
    pub fn step(&mut self, state: &mut GameState) -> Result<Option<BotAction>, Failure> {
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
