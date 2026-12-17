use super::tests_affinity_support::choose;
use super::tests_esper_support::{alice_has_priority, bobs_turn};
use super::tests_support::{add_mana, game, in_hand, in_library, permanent, resolve, ALICE, BOB};
use super::tests_toolbox_support::pool;
use crate::engine::actions::legality::ACTIVATION_CONDITION_UNMET;
use crate::engine::actions::tests_support::assert_illegal;
use crate::engine::actions::{activate_ability, activate_mana_ability, play_land};
use crate::engine::legal_actions::{for_player, LegalAction};
use crate::game::card::ObjectId;
use crate::game::mana::{ManaProduction, ManaType};
use crate::game::state::GameState;

const RIVER: &str = "River of Tears";
const BLUE: usize = 0;
const BLACK: usize = 1;
const FETCH: usize = 0;

fn listed_mana(state: &GameState, player_id: &str, land: ObjectId) -> Vec<Vec<ManaProduction>> {
    for_player(state, player_id)
        .into_iter()
        .filter_map(|action| match action {
            LegalAction::ActivateManaAbility {
                object_id,
                mana_produced,
                ..
            } if object_id == land => Some(mana_produced),
            _ => None,
        })
        .collect()
}

#[test]
fn river_of_tears_adds_blue_when_no_land_was_played_this_turn() {
    let mut state = game();
    let river = permanent(&mut state, ALICE, RIVER);

    assert_eq!(
        listed_mana(&state, ALICE, river),
        vec![vec![ManaProduction::new(ManaType::Blue, 1)]]
    );
    assert_illegal(
        activate_mana_ability(&mut state, ALICE, river, BLACK),
        ACTIVATION_CONDITION_UNMET,
    );
    activate_mana_ability(&mut state, ALICE, river, BLUE).unwrap();

    assert_eq!(pool(&state, ALICE, ManaType::Blue), 1);
    assert_eq!(pool(&state, ALICE, ManaType::Black), 0);
}

#[test]
fn river_of_tears_adds_black_after_its_controller_played_a_land() {
    let mut state = game();
    let river = permanent(&mut state, ALICE, RIVER);
    let swamp = in_hand(&mut state, ALICE, "Swamp");

    play_land(&mut state, ALICE, swamp).unwrap();

    assert_eq!(
        listed_mana(&state, ALICE, river),
        vec![vec![ManaProduction::new(ManaType::Black, 1)]]
    );
    assert_illegal(
        activate_mana_ability(&mut state, ALICE, river, BLUE),
        ACTIVATION_CONDITION_UNMET,
    );
    activate_mana_ability(&mut state, ALICE, river, BLACK).unwrap();

    assert_eq!(pool(&state, ALICE, ManaType::Black), 1);
    assert_eq!(pool(&state, ALICE, ManaType::Blue), 0);
}

#[test]
fn river_of_tears_played_this_turn_adds_black() {
    let mut state = game();
    let river = in_hand(&mut state, ALICE, RIVER);

    play_land(&mut state, ALICE, river).unwrap();
    activate_mana_ability(&mut state, ALICE, river, BLACK).unwrap();

    assert_eq!(pool(&state, ALICE, ManaType::Black), 1);
}

#[test]
fn river_of_tears_adds_blue_after_an_opponent_played_a_land() {
    let mut state = game();
    let river = permanent(&mut state, ALICE, RIVER);
    let mountain = in_hand(&mut state, BOB, "Mountain");
    bobs_turn(&mut state);
    play_land(&mut state, BOB, mountain).unwrap();
    alice_has_priority(&mut state);

    activate_mana_ability(&mut state, ALICE, river, BLUE).unwrap();

    assert_eq!(pool(&state, ALICE, ManaType::Blue), 1);
}

// CR 305.4: a land that an effect puts onto the battlefield was not
// played.
#[test]
fn river_of_tears_adds_blue_after_a_fetch_land_found_a_land() {
    let mut state = game();
    let river = permanent(&mut state, ALICE, RIVER);
    let strand = permanent(&mut state, ALICE, "Flooded Strand");
    in_library(&mut state, ALICE, &["Island"]);
    add_mana(&mut state, ALICE, ManaType::White, 1);

    activate_ability(&mut state, ALICE, strand, FETCH, vec![], &[]).unwrap();
    resolve(&mut state);
    choose(&mut state, ALICE, "Island");
    activate_mana_ability(&mut state, ALICE, river, BLUE).unwrap();

    assert_eq!(pool(&state, ALICE, ManaType::Blue), 1);
}

#[test]
fn river_of_tears_adds_blue_again_on_the_next_turn() {
    let mut state = game();
    let river = permanent(&mut state, ALICE, RIVER);
    let swamp = in_hand(&mut state, ALICE, "Swamp");
    play_land(&mut state, ALICE, swamp).unwrap();

    state.advance_turn();
    alice_has_priority(&mut state);
    activate_mana_ability(&mut state, ALICE, river, BLUE).unwrap();

    assert_eq!(pool(&state, ALICE, ManaType::Blue), 1);
}
