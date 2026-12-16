use crate::engine::actions::ActionError;
use crate::game::card::{ObjectId, PlayerId};
use crate::game::continuous::{Duration, RuleEffectKind};
use crate::game::effect::extended::{ExtendedAnswer, ExtendedEffect};
use crate::game::effect::tempo::TempoEffect;
use crate::game::effect::{Effect, TokenDefinition, TokenSource};
use crate::game::stack::SpellTarget;
use crate::game::state::{
    AnswerContinuation, Continuation, DecisionKind, GameState, PendingDecision,
    ResolutionCompletion, ResolutionContext,
};
use crate::game::zone::ZoneType;

use super::super::super::etb::{enter_battlefield_resuming, Entry};
use super::super::refs::referenced_players;
use super::super::tokens::new_token;
use super::continuation;

const HAND_PROMPT: &str = "Choose a card to put into your hand";
const EXILE_PROMPT: &str = "Choose a card to exile. You may play it this turn";
const ATTACH_PROMPT: &str = "Attach this Equipment to the token";
const ONE_CARD: u32 = 1;
const LIBRARY_BOTTOM: usize = 0;

/// Effects of the prowess decks.
pub(super) fn resolve(
    state: &mut GameState,
    effect: &TempoEffect,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    match effect {
        TempoEffect::LookHandBottomExile { count } => {
            let top = top_of_library(state, &context.controller, *count);
            if top.is_empty() {
                return Ok(());
            }
            work.push(TempoEffect::ExileOneOfLooked { cards: top.clone() }.into());
            ask_one(
                state,
                top,
                ZoneType::Hand,
                HAND_PROMPT,
                context,
                work,
                completion,
            );
        }
        TempoEffect::ExileOneOfLooked { cards } => {
            let left = still_in_library(state, &context.controller, cards);
            work.push(
                TempoEffect::FinishLooked {
                    cards: left.clone(),
                }
                .into(),
            );
            // The parts happen in the printed order: hand, bottom, exile.
            if left.len() > ONE_CARD as usize {
                ask_one(
                    state,
                    left,
                    ZoneType::Exile,
                    EXILE_PROMPT,
                    context,
                    work,
                    completion,
                );
            }
        }
        TempoEffect::FinishLooked { cards } => finish_looked(state, cards, &context.controller),
        TempoEffect::CreateTokenMayAttachSource { token } => {
            create_token_may_attach(state, token, context, work, completion)?;
        }
        TempoEffect::AttachSourceTo { object_id } => {
            state.attach(context.source_id, *object_id);
        }
        TempoEffect::CreateTappedToken { token, player } => {
            let source = TokenSource::Defined(token.clone());
            for owner in referenced_players(state, player, context) {
                let object_id = new_token(state, &owner, &source, context)?;
                let resume =
                    Continuation::effects(context.clone(), work.clone(), completion.clone());
                match enter_battlefield_resuming(state, object_id, Some(resume))? {
                    Entry::Entered => {
                        if let Some(card) = state.objects.get_mut(&object_id) {
                            card.tapped = true;
                        }
                    }
                    Entry::AwaitsChoice => return Ok(()),
                }
            }
        }
        TempoEffect::PlotSource => state.plot(context.source_id),
    }
    Ok(())
}

/// The top `count` cards of the library, top card first.
fn top_of_library(state: &GameState, player: &PlayerId, count: u32) -> Vec<ObjectId> {
    state
        .player_zones
        .get(player)
        .map(|zones| {
            zones
                .library
                .iter()
                .rev()
                .take(count as usize)
                .copied()
                .collect()
        })
        .unwrap_or_default()
}

fn still_in_library(state: &GameState, player: &PlayerId, cards: &[ObjectId]) -> Vec<ObjectId> {
    let Some(zones) = state.player_zones.get(player) else {
        return vec![];
    };
    cards
        .iter()
        .copied()
        .filter(|card| zones.library.contains(card))
        .collect()
}

fn ask_one(
    state: &mut GameState,
    cards: Vec<ObjectId>,
    destination: ZoneType,
    prompt: &str,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
) {
    let answer = AnswerContinuation::Extended(ExtendedAnswer::MoveChosen { destination });
    state.pending_decision = Some(PendingDecision {
        player_id: context.controller.clone(),
        kind: DecisionKind::ChooseObjects {
            min: ONE_CARD,
            max: ONE_CARD,
            legal: cards.into_iter().map(SpellTarget::Object).collect(),
            reveal_hidden: true,
            allow_repeats: false,
        },
        prompt: prompt.into(),
        continuation: continuation(context, work, completion, answer),
    });
}

/// CR 305.1, 601.3b: the controller may play the exiled cards this turn.
/// The cards that stayed in the library go to its bottom.
fn finish_looked(state: &mut GameState, cards: &[ObjectId], controller: &PlayerId) {
    for card in cards {
        if state.exile.contains(card) {
            state.add_rule_effect(
                RuleEffectKind::MayPlay {
                    object_id: *card,
                    player: controller.clone(),
                },
                Duration::UntilEndOfTurn,
            );
            continue;
        }
        let Some(zones) = state.player_zones.get_mut(controller) else {
            continue;
        };
        if let Some(position) = zones.library.iter().position(|id| id == card) {
            zones.library.remove(position);
            zones.library.insert(LIBRARY_BOTTOM, *card);
        }
    }
}

/// CR 111.2: the controller creates the token, then chooses whether the
/// source becomes attached to it.
fn create_token_may_attach(
    state: &mut GameState,
    token: &TokenDefinition,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    let source = TokenSource::Defined(Box::new(token.clone()));
    let object_id = new_token(state, &context.controller, &source, context)?;
    work.push(
        ExtendedEffect::May {
            effect: TempoEffect::AttachSourceTo { object_id }.into(),
            description: ATTACH_PROMPT.into(),
        }
        .into(),
    );
    let resume = Continuation::effects(context.clone(), work.clone(), completion.clone());
    enter_battlefield_resuming(state, object_id, Some(resume))?;
    Ok(())
}
