use super::{for_player, LegalAction};
use crate::cards::card_by_name;
use crate::engine::actions::check_state_and_triggers;
use crate::game::card::ObjectId;
use crate::game::mana::{ManaType, SymbolPayment};
use crate::game::phases_and_steps::Phase;
use crate::game::stack::StackEntryKind;
use crate::game::state::tests_helper::{add_object, add_to_hand, stack_library, two_player_game};
use crate::game::state::GameState;
use crate::store::action::GameAction;

const ALICE: &str = "alice";
const LIBRARY: [&str; 2] = ["Island", "Forest"];
const SAGA: &str = "Urza's Saga";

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
                ..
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
        chosen_permanent: None,
        paying_for: None,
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

fn resolve_stack(state: &mut GameState) {
    while !state.stack.is_empty() {
        let player_id = state.priority_player().id.clone();
        GameAction::PassPriority.apply(state, &player_id).unwrap();
    }
}

/// Urza's Saga after chapters I and II, so it has "{T}: Add {C}" and
/// "{2}, {T}: Create a Construct token".
fn saga_after_two_chapters(state: &mut GameState) -> ObjectId {
    let saga = add_to_hand(state, SAGA, ALICE);
    GameAction::PlayLand { object_id: saga }
        .apply(state, ALICE)
        .unwrap();
    resolve_stack(state);
    state.add_precombat_lore_counters();
    check_state_and_triggers(state);
    resolve_stack(state);
    saga
}

fn tap_for(state: &mut GameState, land: ObjectId, mana_type: ManaType) {
    let tap = GameAction::ActivateManaAbility {
        object_id: land,
        ability_index: mana_ability_for(state, land, mana_type),
        chosen_permanent: None,
        paying_for: None,
    };
    tap.apply(state, ALICE).unwrap();
}

// CR 602.2b, 601.2h: the Saga taps itself as a cost of its Construct
// ability, so the {2} comes from other sources.
#[test]
fn urzas_saga_makes_a_construct_with_mana_from_two_other_lands() {
    let mut state = main_phase();
    let saga = saga_after_two_chapters(&mut state);
    let island = permanent(&mut state, "Island");
    let forest = permanent(&mut state, "Forest");
    let (ability_index, symbols) =
        listed_ability(&state, saga).expect("the Construct ability is listed");
    assert_eq!(symbols, ["{2}"]);

    tap_for(&mut state, island, ManaType::Blue);
    tap_for(&mut state, forest, ManaType::Green);
    let construct = GameAction::ActivateAbility {
        object_id: saga,
        ability_index,
        targets: vec![],
        payment: vec![SymbolPayment {
            paid_with: vec![ManaType::Blue, ManaType::Green],
        }],
        hold_priority: true,
    };
    construct.apply(&mut state, ALICE).unwrap();

    assert!(state.objects[&saga].tapped);
    assert!(state.stack.entries().iter().any(
        |entry| matches!(entry.kind, StackEntryKind::Ability { source_id, .. } if source_id == saga)
    ));
}

// CR 602.2b, 601.2h: a Saga that is tapped for mana cannot pay the {T} of
// its Construct ability, so the ability is not offered.
#[test]
fn urzas_saga_tapped_for_mana_does_not_list_its_construct_ability() {
    let mut state = main_phase();
    let saga = saga_after_two_chapters(&mut state);
    permanent(&mut state, "Island");
    permanent(&mut state, "Forest");
    assert!(listed_ability(&state, saga).is_some());

    tap_for(&mut state, saga, ManaType::Colorless);

    assert!(listed_ability(&state, saga).is_none());
}
