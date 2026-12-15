use crate::game::card::{CardType, ObjectId};
use crate::game::effect::extended::ExtendedAnswer;
use crate::game::effect::Effect;
use crate::game::stack::SpellTarget;
use crate::game::state::{
    AnswerContinuation, Continuation, DecisionKind, GameState, PendingDecision,
    ResolutionCompletion, ResolutionContext,
};

pub(crate) const BASIC_LAND_TYPES: [&str; 5] = ["Plains", "Island", "Swamp", "Mountain", "Forest"];

fn prompt(land_type: &str) -> String {
    format!(
        "Choose a {land_type} to destroy. A land with several basic land types can be chosen \
         for each of them."
    )
}

fn lands_of_type(state: &GameState, land_type: &str) -> Vec<SpellTarget> {
    state
        .battlefield
        .iter()
        .copied()
        .filter(|id| {
            state.effective_card(*id).is_some_and(|card| {
                card.card_types.contains(&CardType::Land)
                    && card.subtypes.iter().any(|subtype| subtype == land_type)
            })
        })
        .map(SpellTarget::Object)
        .collect()
}

/// "Choose a land of each basic land type" (Sundering Titan) asks once per
/// basic land type, so every land in the legal list of a question is a right
/// answer. This asks about the first type in `types` that a land on the
/// battlefield has. It returns `chosen` when no type is left to ask about.
pub(crate) fn ask_basic_land(
    state: &mut GameState,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
    types: &[String],
    chosen: Vec<ObjectId>,
) -> Option<Vec<ObjectId>> {
    let Some((index, legal)) = types
        .iter()
        .enumerate()
        .map(|(index, land_type)| (index, lands_of_type(state, land_type)))
        .find(|(_, legal)| !legal.is_empty())
    else {
        return Some(chosen);
    };
    let answer = AnswerContinuation::Extended(ExtendedAnswer::ChooseBasicLands {
        types: types[index..].to_vec(),
        chosen,
    });
    state.pending_decision = Some(PendingDecision {
        player_id: context.controller.clone(),
        kind: DecisionKind::ChooseObjects {
            min: 1,
            max: 1,
            legal,
            reveal_hidden: false,
            allow_repeats: false,
        },
        prompt: prompt(&types[index]),
        continuation: Continuation::new(context.clone(), work.to_vec(), completion.clone(), answer),
    });
    None
}

/// The basic land types the lands on the battlefield have, in the order the
/// questions ask about them.
pub(crate) fn basic_land_types_present(state: &GameState) -> Vec<String> {
    BASIC_LAND_TYPES
        .iter()
        .filter(|land_type| !lands_of_type(state, land_type).is_empty())
        .map(|land_type| (*land_type).to_string())
        .collect()
}

/// A land chosen for several types is destroyed once.
pub(crate) fn destroy_chosen(state: &mut GameState, chosen: &[ObjectId]) {
    let mut destroyed: Vec<ObjectId> = vec![];
    for object_id in chosen {
        if !destroyed.contains(object_id) && state.battlefield.contains(object_id) {
            destroyed.push(*object_id);
            state.send_to_graveyard(*object_id);
        }
    }
}
