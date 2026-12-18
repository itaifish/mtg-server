use std::collections::HashMap;

use crate::game::card::{CardType, ObjectId};
use crate::game::effect::extended::ExtendedAnswer;
use crate::game::state::{
    AnswerContinuation, Continuation, DecisionKind, GameState, PendingDecision,
};

const CREATURE_TYPE_PROMPT: &str = "Choose a creature type";
const ONE_TYPE: u32 = 1;

/// CR 205.3m: the creature types the player is offered as a permanent
/// enters. They are the creature types of the creature cards the player
/// owns, the most common first, so the list stays short.
pub(crate) fn creature_type_options(state: &GameState, player_id: &str) -> Vec<String> {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for card in state.objects.values() {
        let definition = &card.definition;
        if card.owner != player_id || !definition.card_types.contains(&CardType::Creature) {
            continue;
        }
        for subtype in &definition.subtypes {
            *counts.entry(subtype.as_str()).or_default() += 1;
        }
    }
    let mut options: Vec<(&str, usize)> = counts.into_iter().collect();
    options.sort_by(|(a, a_count), (b, b_count)| b_count.cmp(a_count).then(a.cmp(b)));
    options
        .into_iter()
        .map(|(name, _)| name.to_string())
        .collect()
}

/// CR 614.1c, 614.12: asks the controller of the entering object for its
/// creature type, one of `options`.
pub(crate) fn ask_creature_type(
    state: &mut GameState,
    player_id: String,
    object_id: ObjectId,
    options: Vec<String>,
    tapped: bool,
    then: Option<Continuation>,
) {
    let answer = ExtendedAnswer::CreatureTypeAsEnters {
        object_id,
        options: options.clone(),
        tapped,
        then: then.map(Box::new),
    };
    state.pending_decision = Some(PendingDecision {
        player_id,
        kind: DecisionKind::ChooseMode {
            min: ONE_TYPE,
            max: ONE_TYPE,
            options,
        },
        prompt: CREATURE_TYPE_PROMPT.into(),
        continuation: Continuation::after(AnswerContinuation::Extended(answer)),
    });
}
