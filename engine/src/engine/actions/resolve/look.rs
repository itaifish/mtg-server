use crate::game::card::{ObjectId, PlayerId};
use crate::game::effect::{Effect, LookKind, LookState, PlayerSpec, Value};
use crate::game::state::{
    AnswerContinuation, Continuation, GameState, ResolutionCompletion, ResolutionContext,
};
use crate::game::zone::ZoneType;

use super::super::ActionError;
use super::decision::{choose_one_then, object_name, object_names};
use super::refs::{eval_value, search_player};
use super::unimplemented;

const TOP_PROMPT: &str = "Choose the next card for the top of your library";
const SCRY_BOTTOM_PROMPT: &str = "Choose the next card for the bottom of your library";
const SURVEIL_BOTTOM_PROMPT: &str = "Choose the next card for your graveyard";

/// Scry and surveil, and the steps that resume them.
pub(super) fn resolve(
    state: &mut GameState,
    effect: &Effect,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    match effect {
        Effect::Scry { count, player } => start_look(
            state,
            LookKind::Scry,
            count,
            player,
            context,
            work,
            completion,
        ),
        Effect::Surveil { count, player } => start_look(
            state,
            LookKind::Surveil,
            count,
            player,
            context,
            work,
            completion,
        ),
        Effect::LookStep(look) => {
            look_step(state, look.clone(), context, work, completion);
            Ok(())
        }
        Effect::FinishLook(look) => {
            finish_look(state, look, context);
            Ok(())
        }
        _ => Err(unimplemented(effect)),
    }
}

/// CR 701.22a, 701.25a: look at the top cards, then order them. Scry puts
/// some on the bottom, surveil puts some in the graveyard.
fn start_look(
    state: &mut GameState,
    kind: LookKind,
    count: &Value,
    player: &PlayerSpec,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    let count = eval_value(state, count, context)?;
    let player_id = search_player(state, player, context);
    let library = state
        .player_zones
        .get(&player_id)
        .map(|zones| zones.library.clone())
        .unwrap_or_default();
    let count = (count as usize).min(library.len());
    if count == 0 {
        return Ok(());
    }
    let looked_at = library[library.len() - count..]
        .iter()
        .rev()
        .copied()
        .collect();
    let look = LookState {
        kind,
        player: player.clone(),
        looked_at,
        index: 0,
        bottom: vec![],
        top: vec![],
        ordered_top: vec![],
        ordered_bottom: vec![],
        bottom_ordered: false,
        top_ordered: false,
    };
    look_step(state, look, context, work, completion);
    Ok(())
}

/// The two piles a look sorts the cards into. The top pile is ordered first.
#[derive(Clone, Copy)]
enum Pile {
    Top,
    Bottom,
}

const PILES: [Pile; 2] = [Pile::Top, Pile::Bottom];

impl Pile {
    /// The cards still to order, the cards in order, and whether the pile
    /// is done.
    fn parts(self, look: &mut LookState) -> (&mut Vec<ObjectId>, &mut Vec<ObjectId>, &mut bool) {
        match self {
            Pile::Top => (&mut look.top, &mut look.ordered_top, &mut look.top_ordered),
            Pile::Bottom => (
                &mut look.bottom,
                &mut look.ordered_bottom,
                &mut look.bottom_ordered,
            ),
        }
    }

    fn prompt(self, kind: &LookKind) -> &'static str {
        match (self, kind) {
            (Pile::Top, _) => TOP_PROMPT,
            (Pile::Bottom, LookKind::Scry) => SCRY_BOTTOM_PROMPT,
            (Pile::Bottom, LookKind::Surveil) => SURVEIL_BOTTOM_PROMPT,
        }
    }

    /// The look after `object_id` is put next in this pile's order.
    fn order_next(self, look: &LookState, object_id: ObjectId) -> LookState {
        let mut next = look.clone();
        let (unordered, ordered, _) = self.parts(&mut next);
        unordered.retain(|other| *other != object_id);
        ordered.push(object_id);
        next
    }
}

fn look_step(
    state: &mut GameState,
    mut look: LookState,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
) {
    let player_id = search_player(state, &look.player, context);
    if look.index < look.looked_at.len() {
        ask_pile(state, &look, player_id, context, work, completion);
        return;
    }

    for pile in PILES {
        let (unordered, ordered, done) = pile.parts(&mut look);
        if *done {
            continue;
        }
        if unordered.len() <= 1 {
            ordered.append(unordered);
            *done = true;
            continue;
        }
        let pending = unordered.clone();
        let options = object_names(state, &pending);
        let effects = pending
            .iter()
            .map(|object_id| Effect::LookStep(pile.order_next(&look, *object_id)))
            .collect();
        let prompt = pile.prompt(&look.kind);
        let answer = AnswerContinuation::ChooseOptions { options: effects };
        let continuation =
            Continuation::new(context.clone(), work.to_vec(), completion.clone(), answer);
        state.pending_decision = Some(choose_one_then(player_id, prompt, options, continuation));
        return;
    }

    finish_look(state, &look, context);
}

/// Asks whether the next looked-at card goes to the bottom pile.
fn ask_pile(
    state: &mut GameState,
    look: &LookState,
    player_id: PlayerId,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
) {
    let object_id = look.looked_at[look.index];
    let name = object_name(state, object_id);
    let mut yes_state = look.clone();
    yes_state.index += 1;
    yes_state.bottom.push(object_id);
    let mut no_state = look.clone();
    no_state.index += 1;
    no_state.top.push(object_id);
    let question = match look.kind {
        LookKind::Scry => format!("Put {name} on the bottom of your library?"),
        LookKind::Surveil => format!("Put {name} into your graveyard?"),
    };
    let answer = AnswerContinuation::YesNo {
        yes: vec![Effect::LookStep(yes_state)],
        no: vec![Effect::LookStep(no_state)],
    };
    let continuation =
        Continuation::new(context.clone(), work.to_vec(), completion.clone(), answer);
    state.pending_decision = Some(crate::game::state::PendingDecision {
        player_id,
        kind: crate::game::state::DecisionKind::YesNo,
        prompt: question,
        continuation,
    });
}

fn finish_look(state: &mut GameState, look: &LookState, context: &ResolutionContext) {
    let player_id = search_player(state, &look.player, context);
    if look.kind == LookKind::Surveil {
        for object_id in &look.ordered_bottom {
            if state.find_zone(*object_id).is_some() {
                state.move_object(*object_id, ZoneType::Graveyard);
            }
        }
    } else {
        put_on_bottom(state, &player_id, &look.ordered_bottom);
    }
    put_on_top(state, &player_id, &look.ordered_top);
}

/// Puts cards on top of the library in the given top-to-bottom order.
fn put_on_top(state: &mut GameState, player_id: &str, order: &[ObjectId]) {
    let Some(zones) = state.player_zones.get_mut(player_id) else {
        return;
    };
    for object_id in order.iter().rev() {
        zones.library.retain(|id| id != object_id);
        zones.library.push(*object_id);
    }
}

/// Puts cards on the bottom of the library in the given top-to-bottom order.
fn put_on_bottom(state: &mut GameState, player_id: &str, order: &[ObjectId]) {
    let Some(zones) = state.player_zones.get_mut(player_id) else {
        return;
    };
    for object_id in order {
        zones.library.retain(|id| id != object_id);
        zones.library.insert(0, *object_id);
    }
}
