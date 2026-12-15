use crate::cards::all_card_names;
use crate::game::card::PlayerId;
use crate::game::effect::extended::{ExtendedAnswer, NameChoicePurpose};
use crate::game::state::{
    AnswerContinuation, Continuation, DecisionKind, GameState, PendingDecision,
};

const CARD_NAME_PROMPT: &str = "Choose a card name";
const ONE_NAME: u32 = 1;

/// CR 201.3: the player chooses the name of a card, from every card name
/// the game knows.
pub(crate) fn ask_card_name(
    state: &mut GameState,
    controller: &PlayerId,
    purpose: NameChoicePurpose,
    resume: impl FnOnce(AnswerContinuation) -> Continuation,
) {
    let mut names: Vec<String> = all_card_names().into_iter().map(str::to_string).collect();
    names.sort();
    state.pending_decision = Some(PendingDecision {
        player_id: controller.clone(),
        kind: DecisionKind::ChooseMode {
            min: ONE_NAME,
            max: ONE_NAME,
            options: names.clone(),
        },
        prompt: CARD_NAME_PROMPT.into(),
        continuation: resume(AnswerContinuation::Extended(ExtendedAnswer::NameChoice {
            purpose,
            names,
        })),
    });
}
