use super::card_by_name;
use super::tests_affinity_support::cast_way;
use super::tests_control_support::legal_objects;
use super::tests_deck_tron::mode_index;
use super::tests_rakdos_support::settle;
use super::tests_support::{
    add_mana, answer, cast, custom_permanent, game, hand, in_hand, in_library, life, object,
    permanent, player, resolve, tokens_named, ALICE, BOB,
};
use super::tokens::by_name;
use crate::engine::actions::tests_support::pass_all;
use crate::engine::actions::{check_state_and_triggers, pass_priority};
use crate::game::card::{CardDefinition, ObjectId};
use crate::game::casting::CastWay;
use crate::game::counter::CounterType;
use crate::game::keyword::Keyword;
use crate::game::mana::ManaType;
use crate::game::state::{DecisionAnswer, GameState};
use crate::game::zone::ZoneType;

const BINDING: &str = "Leyline Binding";
const NAMED: &str = "Ragavan, Nimble Pilferer";
const STARTING_LIFE: i32 = 20;
const GUIDE_LIFE: i32 = 1;
const PRINTED_COST: u32 = 6;
const COST_WITH_THREE_TYPES: u32 = 3;

fn three_basic_types(state: &mut GameState) {
    permanent(state, ALICE, "Plains");
    permanent(state, ALICE, "Steam Vents");
}

/// Alice casts Leyline Binding for white mana and its trigger targets
/// `target`.
fn bind(state: &mut GameState, target: ObjectId) -> ObjectId {
    let binding = in_hand(state, ALICE, BINDING);
    add_mana(state, ALICE, ManaType::White, PRINTED_COST);
    cast(state, ALICE, binding, vec![]).unwrap();
    resolve(state);
    // The engine asks only when there is more than one legal target.
    if state.pending_decision.is_some() {
        answer(state, ALICE, DecisionAnswer::Objects(vec![object(target)]));
    }
    resolve(state);
    binding
}

fn empty_pool(state: &mut GameState, player_id: &str) {
    state.get_player_mut(player_id).unwrap().mana_pool = Default::default();
}

// CR 207.2c, 601.2f
#[test]
fn leyline_binding_costs_one_less_for_each_basic_land_type() {
    let mut state = game();
    let binding = in_hand(&mut state, ALICE, BINDING);
    add_mana(&mut state, ALICE, ManaType::White, PRINTED_COST - 1);
    assert!(cast(&mut state, ALICE, binding, vec![]).is_err());
    empty_pool(&mut state, ALICE);

    three_basic_types(&mut state);
    add_mana(
        &mut state,
        ALICE,
        ManaType::White,
        COST_WITH_THREE_TYPES - 1,
    );
    assert!(cast(&mut state, ALICE, binding, vec![]).is_err());
    add_mana(&mut state, ALICE, ManaType::White, 1);
    cast(&mut state, ALICE, binding, vec![]).unwrap();
}

// CR 118.7a: the reduction takes off generic mana only.
#[test]
fn leyline_binding_costs_one_white_with_five_basic_land_types() {
    let mut state = game();
    let binding = in_hand(&mut state, ALICE, BINDING);
    permanent(&mut state, ALICE, "Plains");
    permanent(&mut state, ALICE, "Leyline of the Guildpact");
    add_mana(&mut state, ALICE, ManaType::Red, 1);
    assert!(cast(&mut state, ALICE, binding, vec![]).is_err());
    add_mana(&mut state, ALICE, ManaType::White, 1);
    cast(&mut state, ALICE, binding, vec![]).unwrap();
}

// CR 702.8a
#[test]
fn leyline_binding_has_flash_and_is_cast_in_response_on_the_opponents_spell() {
    let mut state = game();
    let binding = in_hand(&mut state, BOB, BINDING);
    let bolt = in_hand(&mut state, ALICE, "Lightning Bolt");
    add_mana(&mut state, ALICE, ManaType::Red, 1);
    add_mana(&mut state, BOB, ManaType::White, PRINTED_COST);
    cast(&mut state, ALICE, bolt, vec![player(BOB)]).unwrap();
    pass_priority(&mut state, ALICE).unwrap();

    cast(&mut state, BOB, binding, vec![]).unwrap();
}

#[test]
fn leyline_binding_exiles_a_nonland_permanent_an_opponent_controls() {
    let mut state = game();
    let riddler = permanent(&mut state, BOB, "Quantum Riddler");
    let binding = bind(&mut state, riddler);

    assert!(state.battlefield.contains(&binding));
    assert!(state.exile.contains(&riddler));
}

#[test]
fn leyline_binding_targets_no_land_and_nothing_you_control() {
    let mut state = game();
    permanent(&mut state, BOB, "Plains");
    permanent(&mut state, ALICE, "Quantum Riddler");
    let theirs = [
        permanent(&mut state, BOB, "Quantum Riddler"),
        permanent(&mut state, BOB, "Leyline of the Guildpact"),
    ];
    let binding = in_hand(&mut state, ALICE, BINDING);
    add_mana(&mut state, ALICE, ManaType::White, PRINTED_COST);
    cast(&mut state, ALICE, binding, vec![]).unwrap();
    resolve(&mut state);

    assert_eq!(legal_objects(&state), theirs);
}

// CR 610.3, 610.3c, 400.7
#[test]
fn the_exiled_card_returns_under_its_owners_control_when_the_binding_leaves() {
    let mut state = game();
    let riddler = permanent(&mut state, BOB, "Quantum Riddler");
    state
        .objects
        .get_mut(&riddler)
        .unwrap()
        .add_counters(CounterType::plus_one_plus_one(), 1);
    let drawn = in_library(&mut state, BOB, &["Plains", "Island"]);
    let binding = bind(&mut state, riddler);

    state.destroy(binding);
    check_state_and_triggers(&mut state);

    assert!(state.battlefield.contains(&riddler));
    assert_eq!(state.objects[&riddler].controller(), BOB);
    let card = &state.objects[&riddler];
    assert_eq!(card.counter_count(&CounterType::plus_one_plus_one()), 0);
    assert!(card.summoning_sick);
    assert!(state.exiled_until_leaves.is_empty());
    // It entered again, so its enters ability triggers, and the small
    // hand adds one card to the draw.
    settle(&mut state);
    assert_eq!(hand(&state, BOB).len(), drawn.len());
}

// CR 610.3: the card is back before anyone gets priority.
#[test]
fn the_exiled_card_returns_as_a_spell_destroys_the_binding() {
    let mut state = game();
    let riddler = permanent(&mut state, BOB, "Quantum Riddler");
    in_library(&mut state, BOB, &["Plains", "Island"]);
    let binding = bind(&mut state, riddler);
    let tear = in_hand(&mut state, BOB, "Wear // Tear");
    add_mana(&mut state, BOB, ManaType::White, 1);
    pass_priority(&mut state, ALICE).unwrap();

    cast_way(
        &mut state,
        BOB,
        tear,
        CastWay::Normal,
        vec![object(binding)],
    );
    settle(&mut state);

    assert!(state.player_zones[ALICE].graveyard.contains(&binding));
    assert!(state.battlefield.contains(&riddler));
}

// CR 610.3d, 603.6a: the two cards return at the same time, so the Guide
// sees the other creature enter although its exile ended second.
#[test]
fn cards_whose_exiles_end_together_return_at_the_same_time() {
    let mut state = game();
    let bears = permanent(&mut state, BOB, "Grizzly Bears");
    let guide = permanent(&mut state, BOB, "Guide of Souls");
    let first = bind(&mut state, bears);
    let second = bind(&mut state, guide);
    assert!(state.exile.contains(&bears) && state.exile.contains(&guide));

    state.destroy(first);
    state.destroy(second);
    check_state_and_triggers(&mut state);
    settle(&mut state);

    assert!(state.battlefield.contains(&bears) && state.battlefield.contains(&guide));
    assert_eq!(life(&state, BOB), STARTING_LIFE + GUIDE_LIFE);
}

// CR 111.8
#[test]
fn an_exiled_token_does_not_return() {
    let mut state = game();
    let pride = permanent(&mut state, BOB, "Ocelot Pride");
    let token = CardDefinition::from(by_name("Cat").expect("the Cat token"));
    let cat = custom_permanent(&mut state, BOB, token);
    let binding = bind(&mut state, cat);
    assert!(tokens_named(&state, "Cat").is_empty());

    state.destroy(binding);
    check_state_and_triggers(&mut state);

    assert!(tokens_named(&state, "Cat").is_empty());
    assert!(state.battlefield.contains(&pride));
    assert!(state.exiled_until_leaves.is_empty());
}

// CR 610.3b: the Binding left before its ability resolved.
#[test]
fn nothing_is_exiled_when_the_binding_left_before_its_ability_resolves() {
    let mut state = game();
    let riddler = permanent(&mut state, BOB, "Quantum Riddler");
    let binding = in_hand(&mut state, ALICE, BINDING);
    add_mana(&mut state, ALICE, ManaType::White, PRINTED_COST);
    cast(&mut state, ALICE, binding, vec![]).unwrap();
    resolve(&mut state);
    assert!(!state.stack.is_empty());

    state.destroy(binding);
    pass_all(&mut state).unwrap();

    assert!(state.battlefield.contains(&riddler));
    assert!(state.exiled_until_leaves.is_empty());
}

// CR 400.7: a card that left exile is a new object and stays where it is.
#[test]
fn a_card_that_left_exile_does_not_come_back() {
    let mut state = game();
    let riddler = permanent(&mut state, BOB, "Quantum Riddler");
    let binding = bind(&mut state, riddler);
    state.move_object(riddler, ZoneType::Hand);

    state.destroy(binding);
    check_state_and_triggers(&mut state);

    assert_eq!(hand(&state, BOB), vec![riddler]);
}

// CR 614.12a: a returning permanent that chooses a card name as it enters
// asks its owner before it is on the battlefield.
#[test]
fn a_returning_permanent_asks_its_owner_the_question_it_enters_with() {
    let mut state = game();
    let flute = permanent(&mut state, BOB, "Disruptor Flute");
    let binding = bind(&mut state, flute);

    state.destroy(binding);
    check_state_and_triggers(&mut state);

    let decision = state.pending_decision.as_ref().expect("the name choice");
    assert_eq!(decision.player_id, BOB);
    assert!(!state.battlefield.contains(&flute));
    let index = mode_index(&state, NAMED);
    answer(&mut state, BOB, DecisionAnswer::Modes(vec![index]));
    assert!(state.battlefield.contains(&flute));
    assert_eq!(state.objects[&flute].controller(), BOB);
    assert!(state.pending_decision.is_none());
}

#[test]
fn the_binding_has_flash() {
    let card = card_by_name(BINDING).unwrap();
    assert!(card.keywords.contains_key(&Keyword::Flash));
}
