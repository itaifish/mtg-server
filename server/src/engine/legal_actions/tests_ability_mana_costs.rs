use super::{for_player, LegalAction};
use crate::cards::card_by_name;
use crate::game::card::ObjectId;
use crate::game::mana::ManaType;
use crate::game::phases_and_steps::Phase;
use crate::game::stack::StackEntryKind;
use crate::game::state::tests_helper::{add_object, add_to_hand, stack_library, two_player_game};
use crate::game::state::GameState;
use crate::store::action::GameAction;

const ALICE: &str = "alice";
const LIBRARY: [&str; 2] = ["Island", "Forest"];

fn main_phase() -> GameState {
    let mut state = two_player_game();
    state.phase = Phase::PrecombatMain;
    stack_library(&mut state, ALICE, &LIBRARY);
    state
}

fn permanent(state: &mut GameState, name: &str) -> ObjectId {
    let id = add_object(state, ALICE, card_by_name(name).unwrap().clone());
    state.battlefield.insert(id);
    id
}

/// The index and mana symbols of the listed ability of `object_id`.
fn listed_ability(state: &GameState, object_id: ObjectId) -> Option<(usize, Vec<String>)> {
    for_player(state, ALICE)
        .into_iter()
        .find_map(|action| match action {
            LegalAction::ActivateAbility {
                object_id: listed,
                ability_index,
                mana_cost_symbols,
                ..
            } if listed == object_id => Some((ability_index, mana_cost_symbols)),
            _ => None,
        })
}

/// The listed mana ability of `object_id` that adds `mana_type`.
fn mana_ability_for(state: &GameState, object_id: ObjectId, mana_type: ManaType) -> usize {
    for_player(state, ALICE)
        .into_iter()
        .find_map(|action| match action {
            LegalAction::ActivateManaAbility {
                object_id: listed,
                ability_index,
                mana_produced,
            } if listed == object_id
                && mana_produced
                    .iter()
                    .any(|production| production.mana_type == mana_type) =>
            {
                Some(ability_index)
            }
            _ => None,
        })
        .expect("the land's mana ability is listed")
}

#[test]
fn cycling_is_listed_while_only_an_untapped_land_can_pay_for_it() {
    let mut state = main_phase();
    permanent(&mut state, "Breeding Pool");
    let riverwinder = add_to_hand(&mut state, "Striped Riverwinder", ALICE);

    let (_, symbols) =
        listed_ability(&state, riverwinder).expect("cycling is listed with an empty pool");

    assert_eq!(symbols, ["{U}"]);
}

#[test]
fn the_listed_cycling_ability_is_accepted_after_the_land_is_tapped() {
    let mut state = main_phase();
    let pool = permanent(&mut state, "Breeding Pool");
    let riverwinder = add_to_hand(&mut state, "Striped Riverwinder", ALICE);
    let (ability_index, _) = listed_ability(&state, riverwinder).unwrap();

    let tap = GameAction::ActivateManaAbility {
        object_id: pool,
        ability_index: mana_ability_for(&state, pool, ManaType::Blue),
    };
    tap.apply(&mut state, ALICE).unwrap();
    let cycle = GameAction::ActivateAbility {
        object_id: riverwinder,
        ability_index,
        targets: vec![],
        payment: vec![],
        hold_priority: true,
    };
    cycle.apply(&mut state, ALICE).unwrap();

    assert!(state
        .stack
        .entries()
        .iter()
        .any(|entry| matches!(entry.kind, StackEntryKind::Ability { source_id, .. } if source_id == riverwinder)));
}

#[test]
fn channel_is_listed_from_a_board_of_untapped_lands() {
    let mut state = main_phase();
    permanent(&mut state, "Forest");
    permanent(&mut state, "Island");
    let boseiju = add_to_hand(&mut state, "Boseiju, Who Endures", ALICE);
    let opponent_land = add_object(
        &mut state,
        "bob",
        card_by_name("Breeding Pool").unwrap().clone(),
    );
    state.battlefield.insert(opponent_land);

    let (_, symbols) = listed_ability(&state, boseiju).expect("channel is listed");

    assert_eq!(symbols, ["{1}", "{G}"]);
}

#[test]
fn a_battlefield_ability_with_a_colored_cost_is_listed_before_its_mana_is_made() {
    let mut state = main_phase();
    permanent(&mut state, "Mountain");
    let battlements = permanent(&mut state, "Hanweir Battlements");
    permanent(&mut state, "Grizzly Bears");

    let (_, symbols) = listed_ability(&state, battlements).expect("the haste ability is listed");

    assert_eq!(symbols, ["{R}"]);
}
