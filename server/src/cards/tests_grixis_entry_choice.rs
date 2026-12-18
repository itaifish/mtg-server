//! CR 122.6a: the counter of "return to the battlefield with a counter"
//! goes on a permanent whose entry waits for a choice.

use super::builders::{card_type, chosen, restricted, FIRST_TARGET};
use super::tests_grixis_support::{minus_counters, settle, BEARS};
use super::tests_living_end_support::choose_named;
use super::tests_support::{cast, game, in_graveyard, object, power_toughness, ALICE, BOB};
use crate::engine::actions::tests_support::{free_spell, in_hand};
use crate::game::card::CardType;
use crate::game::counter::CounterType;
use crate::game::effect::extended::ExtendedTargetKind;
use crate::game::effect::reanimator::ReanimatorEffect;
use crate::game::effect::{ControllerFilter, Effect, TargetKind};
use crate::game::state::GameState;

const SPIDER_MAN: &str = "Superior Spider-Man";
const SPIDER_MAN_SIZE: i32 = 4;

fn return_any_creature_card_with_a_counter() -> Effect {
    ReanimatorEffect::ReturnWithCounter {
        target: chosen(
            FIRST_TARGET,
            vec![restricted(
                TargetKind::Extended(ExtendedTargetKind::CardInGraveyard),
                ControllerFilter::You,
                vec![card_type(CardType::Creature)],
            )],
        ),
        counter: CounterType::minus_one_minus_one(),
    }
    .into()
}

fn stored(state: &GameState) -> GameState {
    serde_json::from_value(serde_json::to_value(state).expect("serializes")).expect("deserializes")
}

#[test]
fn a_creature_that_chooses_as_it_enters_gets_the_counter_after_the_choice() {
    let mut state = game();
    let spider = in_graveyard(&mut state, ALICE, SPIDER_MAN);
    in_graveyard(&mut state, BOB, BEARS);
    let spell = in_hand(
        &mut state,
        ALICE,
        free_spell(CardType::Sorcery, return_any_creature_card_with_a_counter()),
    );

    cast(&mut state, ALICE, spell, vec![object(spider)]).unwrap();
    settle(&mut state);
    assert!(state.pending_decision.is_some());
    assert_eq!(minus_counters(&state, spider), 0);

    let mut state = stored(&state);
    choose_named(&mut state, ALICE, BEARS);
    settle(&mut state);

    assert!(state.battlefield.contains(&spider));
    assert_eq!(minus_counters(&state, spider), 1);
    assert_eq!(
        power_toughness(&state, spider),
        (SPIDER_MAN_SIZE - 1, SPIDER_MAN_SIZE - 1)
    );
}
