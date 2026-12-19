//! CR 701.20e: "Look at the top four cards of your library" shows the
//! player every one of them, whether or not a card can be taken.

use mtg_engine::engine::actions::resolve_choice;
use mtg_engine::engine::actions::tests_support::{cast_and_resolve, main_phase_game, ALICE, BOB};
use mtg_engine::game::card::{CardDefinition, CardInstance, CardType, ObjectId};
use mtg_engine::game::effect::control::ControlEffect;
use mtg_engine::game::effect::extended::ExtendedFilter;
use mtg_engine::game::effect::{Effect, Filter};
use mtg_engine::game::stack::SpellTarget;
use mtg_engine::game::state::{DecisionAnswer, DecisionKind, GameState};

use crate::conversions::game_state_output;

const LOOK_COUNT: u32 = 4;
const LAND: &str = "Quiet Meadow";
const CREATURE: &str = "Patient Ox";
const FIRST_INSTANT: &str = "Sudden Spark";
const SECOND_INSTANT: &str = "Late Answer";
const BELOW_THE_LOOK: &str = "Fifth Card";

/// Puts a card on top of Alice's library.
fn on_top(state: &mut GameState, name: &str, card_type: CardType) -> ObjectId {
    let id = state.new_object_id();
    let definition = CardDefinition {
        name: name.into(),
        card_types: vec![card_type],
        ..Default::default()
    };
    state
        .objects
        .insert(id, CardInstance::new(id, ALICE, definition));
    state.player_zones.get_mut(ALICE).unwrap().library.push(id);
    id
}

/// "Look at the top four cards of your library. You may reveal an instant
/// card from among them and put it into your hand. Put the rest on the
/// bottom of your library in a random order."
fn look() -> Effect {
    ControlEffect::LookAtTopMayTake {
        count: LOOK_COUNT,
        filters: vec![Filter::Extended(ExtendedFilter::CardType(
            CardType::Instant,
        ))],
    }
    .into()
}

fn prompt(state: &GameState) -> &str {
    &state.pending_decision.as_ref().unwrap().prompt
}

#[test]
fn a_look_with_no_card_to_take_still_shows_the_player_every_card() {
    let mut state = main_phase_game();
    let land = on_top(&mut state, LAND, CardType::Land);
    let creature = on_top(&mut state, CREATURE, CardType::Creature);

    cast_and_resolve(&mut state, look(), vec![]).unwrap();

    let decision = state.pending_decision.as_ref().unwrap();
    assert_eq!(decision.player_id, ALICE);
    assert_eq!(
        decision.kind,
        DecisionKind::ChooseObjects {
            min: 0,
            max: 0,
            legal: vec![],
            reveal_hidden: true,
            allow_repeats: false,
        }
    );
    assert!(prompt(&state).contains(LAND));
    assert!(prompt(&state).contains(CREATURE));

    resolve_choice(&mut state, ALICE, DecisionAnswer::Objects(vec![])).unwrap();
    assert!(state.pending_decision.is_none());
    assert!(state.player_zones[ALICE].hand.is_empty());
    let mut library = state.player_zones[ALICE].library.clone();
    library.sort_unstable();
    assert_eq!(library, vec![land, creature]);
}

#[test]
fn a_look_names_the_cards_that_cannot_be_taken_beside_the_ones_that_can() {
    let mut state = main_phase_game();
    let below = on_top(&mut state, BELOW_THE_LOOK, CardType::Instant);
    on_top(&mut state, LAND, CardType::Land);
    let first = on_top(&mut state, FIRST_INSTANT, CardType::Instant);
    on_top(&mut state, CREATURE, CardType::Creature);
    let second = on_top(&mut state, SECOND_INSTANT, CardType::Instant);

    cast_and_resolve(&mut state, look(), vec![]).unwrap();

    for name in [LAND, FIRST_INSTANT, CREATURE, SECOND_INSTANT] {
        assert!(prompt(&state).contains(name), "{name} is looked at");
    }
    assert!(!prompt(&state).contains(BELOW_THE_LOOK));
    let DecisionKind::ChooseObjects {
        min, max, legal, ..
    } = &state.pending_decision.as_ref().unwrap().kind
    else {
        panic!("expected a choice of a card");
    };
    let takeable = vec![SpellTarget::Object(second), SpellTarget::Object(first)];
    assert_eq!((*min, *max, legal), (0, 1, &takeable));

    let answer = DecisionAnswer::Objects(vec![SpellTarget::Object(first)]);
    resolve_choice(&mut state, ALICE, answer).unwrap();
    assert!(state.player_zones[ALICE].hand.contains(&first));
    assert_eq!(state.player_zones[ALICE].library.last(), Some(&below));
}

// CR 701.20e: the cards are shown only to the player who looks.
#[test]
fn only_the_player_who_looks_reads_the_names_of_the_cards() {
    let mut state = main_phase_game();
    on_top(&mut state, LAND, CardType::Land);
    on_top(&mut state, CREATURE, CardType::Creature);

    cast_and_resolve(&mut state, look(), vec![]).unwrap();

    let seen_by_alice = game_state_output(&state, Some(ALICE)).pending_decision;
    assert!(seen_by_alice.is_some_and(|decision| decision.prompt.contains(LAND)));
    assert!(game_state_output(&state, Some(BOB))
        .pending_decision
        .is_none());
    assert!(game_state_output(&state, None).pending_decision.is_none());
}
