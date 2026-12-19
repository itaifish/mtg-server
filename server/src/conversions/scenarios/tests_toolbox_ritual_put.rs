use mtg_engine::cards::tests_control_support::{choose_objects, legal_objects};
use mtg_engine::cards::tests_support::{
    game, go_to_end_step, in_library, permanent, resolve, ALICE,
};
use mtg_engine::game::state::GameState;

use crate::conversions::pending_decision_info;

const RITUAL: &str = "Birthing Ritual";
const WOLF: &str = "Young Wolf";
const SAMWISE: &str = "Samwise Gamgee";
const YAWGMOTH: &str = "Yawgmoth, Thran Physician";
const GRIST: &str = "Grist, the Hunger Tide";
const FOREST: &str = "Forest";

fn shown_cards(state: &GameState) -> Vec<i64> {
    let pending = state.pending_decision.clone().expect("a decision");
    let decision = pending_decision_info(state, &pending);
    let objects = decision.decision.as_choose_objects().unwrap();
    objects.cards.iter().map(|card| card.object_id).collect()
}

#[test]
fn the_put_decision_shows_every_card_that_was_looked_at_once() {
    let mut state = game();
    permanent(&mut state, ALICE, RITUAL);
    let wolf = permanent(&mut state, ALICE, WOLF);
    let cards = in_library(
        &mut state,
        ALICE,
        &[
            FOREST, FOREST, FOREST, GRIST, FOREST, YAWGMOTH, SAMWISE, FOREST,
        ],
    );
    let (unseen, looked) = cards.split_first().unwrap();
    let samwise = cards[6];

    go_to_end_step(&mut state);
    resolve(&mut state);
    choose_objects(&mut state, ALICE, &[wolf]);

    assert_eq!(legal_objects(&state), vec![samwise]);
    let shown = shown_cards(&state);
    assert_eq!(shown.len(), looked.len());
    assert!(!shown.contains(&(*unseen as i64)));
    for card in looked {
        assert!(shown.contains(&(*card as i64)));
    }
}
