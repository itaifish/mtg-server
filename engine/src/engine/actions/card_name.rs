use std::collections::BTreeSet;

use crate::cards::all_card_names;
use crate::game::card::PlayerId;
use crate::game::effect::extended::{ExtendedAnswer, NameChoicePurpose};
use crate::game::state::{
    AnswerContinuation, Continuation, DecisionKind, GameState, PendingDecision,
};
use crate::game::zone::ZoneType;

const CARD_NAME_PROMPT: &str = "Choose a card name";
const ONE_NAME: u32 = 1;
/// CR 400.2: the zones whose cards every player can see.
const PUBLIC_ZONES: [ZoneType; 4] = [
    ZoneType::Battlefield,
    ZoneType::Graveyard,
    ZoneType::Exile,
    ZoneType::Stack,
];

/// CR 201.3: the player chooses the name of a card, from every card name
/// the game knows. The names of cards in public zones come first, so the
/// likely names are at the top of a long list.
pub(crate) fn ask_card_name(
    state: &mut GameState,
    controller: &PlayerId,
    purpose: NameChoicePurpose,
    resume: impl FnOnce(AnswerContinuation) -> Continuation,
) {
    let names = card_names_public_first(state);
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

/// Every card name in alphabetical order, with the names of cards in public
/// zones before the rest. Tokens are left out, since their names are not
/// card names. Hidden zones do not change the order, so it reveals nothing.
pub(crate) fn card_names_public_first(state: &GameState) -> Vec<String> {
    let all: BTreeSet<&str> = all_card_names().into_iter().collect();
    let seen: BTreeSet<&str> = state
        .objects
        .iter()
        .filter(|(object_id, _)| {
            state
                .find_zone(**object_id)
                .is_some_and(|(zone, _)| PUBLIC_ZONES.contains(&zone))
        })
        .map(|(_, card)| card.definition.name.as_str())
        .filter(|name| all.contains(name))
        .collect();
    let unseen = all.iter().filter(|name| !seen.contains(*name));
    seen.iter()
        .chain(unseen)
        .map(|name| name.to_string())
        .collect()
}
