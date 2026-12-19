use mtg_engine::engine::actions::etb::{enter_battlefield_under, Entry};
use mtg_engine::engine::actions::tests_support::{
    in_hand, land, main_phase_game, on_battlefield, with_entry_modification, ALICE,
};
use mtg_engine::game::ability::AbilityCost;
use mtg_engine::game::card::CardDefinition;
use mtg_engine::game::event::EventModification;
use mtg_engine::game::state::{Continuation, GameState, ResolutionCompletion, ResolutionContext};
use mtg_engine::game::zone::ZoneType;

use super::game_state_output;

const ENTERING: &str = "Entering Land";
const PUTS_IT_THERE: &str = "Carrying Relic";
const SHOCK_LIFE: u32 = 2;

fn entering(modification: EventModification) -> CardDefinition {
    CardDefinition {
        name: ENTERING.into(),
        ..with_entry_modification(land(), modification)
    }
}

/// The work of an ability of another permanent that goes on once the
/// entering permanent is on the battlefield.
fn work_of_another_source(state: &mut GameState) -> Continuation {
    let source_id = on_battlefield(
        state,
        ALICE,
        CardDefinition {
            name: PUTS_IT_THERE.into(),
            ..land()
        },
    );
    let context = ResolutionContext {
        controller: ALICE.into(),
        source_id,
        ..Default::default()
    };
    Continuation::effects(context, vec![], ResolutionCompletion::Nothing)
}

/// The source the API names for the choice that `modification` asks as the
/// permanent enters.
fn source_named_as_it_enters(state: &mut GameState, modification: EventModification) -> String {
    let resume = work_of_another_source(state);
    let card = in_hand(state, ALICE, entering(modification));

    let entry = enter_battlefield_under(state, card, ALICE, Some(resume)).unwrap();

    assert_eq!(entry, Entry::AwaitsChoice);
    game_state_output(state, Some(ALICE))
        .pending_decision
        .expect("Alice has a decision")
        .source_name
        .expect("the choice has a source")
}

// CR 614.12a: the payment is a choice of the permanent that enters.
#[test]
fn a_payment_as_a_permanent_enters_names_the_permanent() {
    let mut state = main_phase_game();
    let pay_or_tapped = EventModification::ChooseOrElse {
        cost: vec![AbilityCost::PayLife(SHOCK_LIFE)],
        fallback: Box::new(EventModification::EntersTapped),
    };

    assert_eq!(
        source_named_as_it_enters(&mut state, pay_or_tapped),
        ENTERING
    );
}

// CR 614.12: "As this permanent enters, choose a card name."
#[test]
fn a_card_name_chosen_as_a_permanent_enters_names_the_permanent() {
    let mut state = main_phase_game();

    assert_eq!(
        source_named_as_it_enters(&mut state, EventModification::ChooseCardName),
        ENTERING
    );
}

// CR 614.12: "As this permanent enters, choose a number."
#[test]
fn a_number_chosen_as_a_permanent_enters_names_the_permanent() {
    let mut state = main_phase_game();

    assert_eq!(
        source_named_as_it_enters(&mut state, EventModification::ChooseNumber),
        ENTERING
    );
}

// CR 707.2, 614.12: the land to copy is chosen as the permanent enters.
#[test]
fn a_copy_chosen_as_a_permanent_enters_names_the_permanent() {
    let mut state = main_phase_game();
    let copy = EventModification::EntersAsCopy {
        from: ZoneType::Battlefield,
        extra_subtypes: vec![],
    };

    assert_eq!(source_named_as_it_enters(&mut state, copy), ENTERING);
}
