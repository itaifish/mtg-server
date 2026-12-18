use crate::engine::actions::legality::ILLEGAL_TARGET;
use crate::engine::actions::ActionError;
use crate::game::card::ObjectId;
use crate::game::casting::{CastRequest, CastWay};
use crate::game::effect::extended::ExtendedAnswer;
use crate::game::mana::{ManaCost, SymbolPayment};
use crate::game::stack::{SpellTarget, StackEntryKind};
use crate::game::state::{AnswerContinuation, GameState, PendingDecision};
use crate::store::action::GameAction;

use super::super::decisions::{minimal_answer, submit};
use super::super::mana::{is_payment_refusal, payment_with_x, ManaSource};

/// CR 702.56a: the trial pays no replicate cost.
const NO_REPLICATE: u32 = 0;
/// More choices than a cast asks for.
const MAX_CAST_CHOICES: usize = 8;

/// What the engine answered to one action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Verdict {
    Accepted,
    /// CR 601.2c: the engine refused a target.
    RefusedTarget,
    /// The mana in the pool did not pay the cost.
    Unpaid,
    /// The engine refused for another reason.
    Refused(String),
    /// The trial says nothing about the action: tapping for mana caused the
    /// refusal, or a choice of the cast had no smallest answer.
    Unsettled,
}

impl Verdict {
    pub(super) fn of(result: Result<(), ActionError>) -> Self {
        match result {
            Ok(()) => Verdict::Accepted,
            Err(ActionError::Illegal(message)) if message == ILLEGAL_TARGET => {
                Verdict::RefusedTarget
            }
            Err(error) if is_payment_refusal(&error) => Verdict::Unpaid,
            Err(ActionError::Unimplemented(_)) => Verdict::Unsettled,
            Err(error) => Verdict::Refused(error.to_string()),
        }
    }
}

/// The game with the mana sources tapped that paid for an accepted action.
pub(super) struct Paid {
    pub(super) state: GameState,
    pub(super) tapped: Vec<ObjectId>,
}

/// Runs `act` on copies of the game with the first 0, 1, 2, ... of
/// `sources` tapped, until the mana pays.
///
/// The engine lists spells and abilities without checking the mana, so
/// only a refusal with nothing tapped is about the action. A later refusal
/// can come from tapping, such as a land that a cost needs untapped.
pub(super) fn with_mana(
    state: &GameState,
    player: &str,
    sources: &[ManaSource],
    act: &dyn Fn(&mut GameState) -> Verdict,
) -> (Verdict, Option<Paid>) {
    let mut tapped = state.clone();
    for count in 0..=sources.len() {
        let mut trial = tapped.clone();
        match act(&mut trial) {
            Verdict::Unpaid => {}
            Verdict::Accepted => {
                let paid = Paid {
                    state: tapped,
                    tapped: sources[..count]
                        .iter()
                        .map(|source| source.object_id)
                        .collect(),
                };
                return (Verdict::Accepted, Some(paid));
            }
            verdict if count == 0 => return (verdict, None),
            _ => return (Verdict::Unsettled, None),
        }
        let Some(source) = sources.get(count) else {
            break;
        };
        let tap = GameAction::ActivateManaAbility {
            object_id: source.object_id,
            ability_index: source.ability_index,
            chosen_permanent: None,
            paying_for: None,
        };
        // Two sources that each cost life can be lethal together.
        let can_go_on = tap.apply(&mut tapped, player).is_ok()
            && tapped.pending_decision.is_none()
            && tapped
                .living_turn_order
                .iter()
                .any(|living| living == player);
        if !can_go_on {
            return (Verdict::Unsettled, None);
        }
    }
    (Verdict::Unpaid, None)
}

/// A copy of a game for trials that the engine refuses. The engine checks
/// the targets and the attackers before it changes the game, so the caller
/// keeps a copy that refused one and throws away every other copy.
pub(super) struct Scratch<'a> {
    base: &'a GameState,
    copy: Option<GameState>,
}

impl<'a> Scratch<'a> {
    pub(super) fn new(base: &'a GameState) -> Self {
        Self { base, copy: None }
    }

    pub(super) fn game(&mut self) -> &mut GameState {
        self.copy.get_or_insert_with(|| self.base.clone())
    }

    pub(super) fn throw_away(&mut self) {
        self.copy = None;
    }
}

fn is_choice_of_cast(decision: &PendingDecision, object_id: ObjectId) -> bool {
    matches!(
        &decision.continuation.answer,
        AnswerContinuation::Extended(ExtendedAnswer::Cast { request, .. })
            if request.object_id == object_id
    )
}

fn is_on_stack_with(state: &GameState, object_id: ObjectId, targets: &[SpellTarget]) -> bool {
    state.stack.entries().iter().any(|entry| {
        matches!(entry.kind, StackEntryKind::Spell { object_id: spell } if spell == object_id)
            && entry.targets == targets
    })
}

/// How a trial casts a spell.
#[derive(Debug, Clone)]
pub(super) struct CastPlan {
    pub(super) object_id: ObjectId,
    pub(super) way: CastWay,
    /// The cards that the cost exiles from the graveyard. `None` leaves
    /// the choice to a decision.
    pub(super) cost_objects: Option<Vec<ObjectId>>,
    /// CR 601.2b: the chosen modes of a modal spell.
    pub(super) modes: Option<Vec<u32>>,
}

/// CR 601.2: casts the spell of `plan` with `targets`, with no optional
/// cost, and gives each choice that is left its smallest answer. The spell
/// is accepted when it is on the stack with the targets.
pub(super) fn cast(
    trial: &mut GameState,
    player: &str,
    plan: &CastPlan,
    targets: &[SpellTarget],
    x: u32,
) -> Verdict {
    let object_id = plan.object_id;
    let request = CastRequest {
        object_id,
        targets: Some(targets.to_vec()),
        modes: plan.modes.clone(),
        way: Some(plan.way),
        cost_objects: plan.cost_objects.clone(),
        optional_costs: Some(vec![]),
        x: Some(x),
        replicate: Some(NO_REPLICATE),
        casualty_considered: true,
        ..Default::default()
    };
    let action = GameAction::CastSpell {
        request: Box::new(request),
        hold_priority: true,
    };
    let started = Verdict::of(action.apply(trial, player));
    if started != Verdict::Accepted {
        return started;
    }
    for _ in 0..MAX_CAST_CHOICES {
        if is_on_stack_with(trial, object_id, targets) {
            return Verdict::Accepted;
        }
        let answer = trial
            .pending_decision
            .clone()
            .filter(|decision| {
                decision.player_id == player && is_choice_of_cast(decision, object_id)
            })
            .and_then(|decision| Some((minimal_answer(&decision)?, decision)));
        let Some((answer, decision)) = answer else {
            return Verdict::Unsettled;
        };
        let answered = Verdict::of(submit(trial, &decision, answer));
        if answered != Verdict::Accepted {
            return answered;
        }
    }
    Verdict::Unsettled
}

/// CR 602.2: activates the ability with `targets` and pays `cost` from the
/// mana pool. The engine checks the targets before it asks for a cost
/// choice, so an activation that waits on one has accepted them.
pub(super) fn activate(
    trial: &mut GameState,
    player: &str,
    (object_id, ability_index): (ObjectId, usize),
    (cost, x): (&ManaCost, u32),
    targets: &[SpellTarget],
) -> Verdict {
    let pool = trial
        .get_player(player)
        .map(|player| player.mana_pool.clone())
        .unwrap_or_default();
    let payment = payment_with_x(&pool, cost, x)
        .into_iter()
        .map(|paid_with| SymbolPayment { paid_with })
        .collect();
    let action = GameAction::ActivateAbility {
        object_id,
        ability_index,
        targets: targets.to_vec(),
        payment,
        hold_priority: true,
    };
    Verdict::of(action.apply(trial, player))
}
