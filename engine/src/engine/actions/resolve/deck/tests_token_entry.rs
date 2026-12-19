//! CR 603.6a: the tokens one effect creates enter the battlefield at the
//! same time, so each token sees the others enter.

use super::create_token_copies;
use crate::cards::card_by_name;
use crate::engine::actions::tests_support::{main_phase_game, ALICE};
use crate::game::card::ObjectId;
use crate::game::effect::{ControllerFilter, Selector};
use crate::game::state::tests_helper::{add_object, triggers_from};
use crate::game::state::{GameState, ResolutionContext};

const GUIDE_OF_SOULS: &str = "Guide of Souls";
const GUIDES: usize = 2;
/// Each token sees the one other token enter.
const TRIGGERS_PER_TOKEN: usize = GUIDES - 1;

fn guide(state: &mut GameState) -> ObjectId {
    let definition = card_by_name(GUIDE_OF_SOULS).unwrap().clone();
    let id = add_object(state, ALICE, definition);
    state.battlefield.insert(id);
    id
}

#[test]
fn token_copies_of_two_guides_of_souls_see_each_other_enter() {
    let mut state = main_phase_game();
    let originals: Vec<ObjectId> = (0..GUIDES).map(|_| guide(&mut state)).collect();
    let context = ResolutionContext {
        controller: ALICE.into(),
        ..Default::default()
    };
    let every_permanent = Selector::Permanents {
        controller: ControllerFilter::You,
        filters: vec![],
    };

    create_token_copies(&mut state, &context, &every_permanent).unwrap();

    let tokens: Vec<ObjectId> = state
        .battlefield
        .iter()
        .copied()
        .filter(|id| !originals.contains(id))
        .collect();
    assert_eq!(tokens.len(), GUIDES);
    for token in tokens {
        assert_eq!(triggers_from(&state, token), TRIGGERS_PER_TOKEN);
    }
    for original in originals {
        assert_eq!(triggers_from(&state, original), GUIDES);
    }
}
