use mtg_engine::cards::tokens;
use mtg_engine::engine::actions::tests_support::{
    main_phase_game, on_battlefield, registered, ALICE, BOB,
};
use mtg_engine::engine::legal_actions::{for_player, LegalAction};
use mtg_engine::game::card::{CardDefinition, ObjectId};
use mtg_engine::game::state::GameState;

use crate::conversions::legal_action_info;

const GOOSE: &str = "Gilded Goose";
const FOREST: &str = "Forest";

fn food(state: &mut GameState, owner: &str) -> ObjectId {
    on_battlefield(state, owner, CardDefinition::from(tokens::food()))
}

fn mana_actions(state: &GameState, source: ObjectId) -> Vec<LegalAction> {
    let actions: Vec<LegalAction> = for_player(state, ALICE)
        .into_iter()
        .filter(|action| {
            matches!(
                action,
                LegalAction::ActivateManaAbility { object_id, .. } if *object_id == source
            )
        })
        .collect();
    assert!(!actions.is_empty(), "{source} has no legal mana ability");
    actions
}

fn candidates(action: &LegalAction) -> &[ObjectId] {
    match action {
        LegalAction::ActivateManaAbility {
            sacrifice_candidates,
            ..
        } => sacrifice_candidates,
        other => panic!("{other:?} is not a mana ability"),
    }
}

#[test]
fn each_goose_mana_ability_lists_the_foods_its_controller_may_sacrifice() {
    let mut state = main_phase_game();
    let goose = on_battlefield(&mut state, ALICE, registered(GOOSE));
    let older_food = food(&mut state, ALICE);
    let newer_food = food(&mut state, ALICE);
    food(&mut state, BOB);
    on_battlefield(&mut state, ALICE, registered(FOREST));

    for action in mana_actions(&state, goose) {
        assert_eq!(candidates(&action), [older_food, newer_food]);
    }
}

#[test]
fn a_mana_ability_that_only_taps_lists_no_candidates() {
    let mut state = main_phase_game();
    let forest = on_battlefield(&mut state, ALICE, registered(FOREST));
    food(&mut state, ALICE);

    for action in mana_actions(&state, forest) {
        assert!(candidates(&action).is_empty());
    }
}

#[test]
fn the_api_action_carries_the_candidates() {
    let mut state = main_phase_game();
    let goose = on_battlefield(&mut state, ALICE, registered(GOOSE));
    let older_food = food(&mut state, ALICE);
    let newer_food = food(&mut state, ALICE);

    for action in mana_actions(&state, goose) {
        let info = legal_action_info(action, &state);

        assert_eq!(
            info.sacrifice_candidates,
            Some(vec![older_food as i64, newer_food as i64])
        );
    }
}

#[test]
fn the_api_action_of_a_mana_ability_that_only_taps_has_no_candidates() {
    let mut state = main_phase_game();
    let forest = on_battlefield(&mut state, ALICE, registered(FOREST));

    for action in mana_actions(&state, forest) {
        let info = legal_action_info(action, &state);

        assert_eq!(info.sacrifice_candidates, None);
    }
}
