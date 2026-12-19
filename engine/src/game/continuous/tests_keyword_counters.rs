use super::{AffectedSelector, ContinuousEffect, Duration, Layer, Modification};
use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::counter::CounterType;
use crate::game::keyword::Keyword;
use crate::game::state::tests_helper::{add_object, two_player_game};
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

const ALICE: &str = "alice";
const MOUNTAIN: &str = "Mountain";
const BEFORE_EVERY_OBJECT: u64 = 0;

fn permanent(state: &mut GameState, definition: CardDefinition) -> ObjectId {
    let id = add_object(state, ALICE, definition);
    state.move_object(id, ZoneType::Battlefield);
    id
}

fn land_with_vigilance() -> CardDefinition {
    let mut definition = CardDefinition {
        name: "Test Land".into(),
        card_types: vec![CardType::Land],
        ..Default::default()
    };
    definition.keywords.insert(Keyword::Vigilance, 1);
    definition
}

fn effect(id: ObjectId, layer: Layer, modification: Modification) -> ContinuousEffect {
    ContinuousEffect::new(
        id,
        layer,
        Duration::UntilEndOfTurn,
        AffectedSelector::Object(id),
        modification,
    )
}

/// CR 305.7: Blood Moon makes nonbasic lands Mountains in layer 4.
fn blood_moon(id: ObjectId) -> ContinuousEffect {
    effect(
        id,
        Layer::Type,
        Modification::SetLandTypes(vec![MOUNTAIN.into()]),
    )
}

#[test]
fn a_keyword_counter_on_a_land_survives_blood_moon() {
    let mut state = two_player_game();
    let land = permanent(&mut state, land_with_vigilance());
    state
        .objects
        .get_mut(&land)
        .unwrap()
        .add_counters(CounterType::Flying, 1);
    state.continuous_effects.add(blood_moon(land));

    let effective = state.effective_card(land).unwrap();

    // CR 122.1b, 613.1f: the counter adds flying in layer 6, after Blood
    // Moon took away the abilities of the rules text in layer 4.
    assert!(effective.has_keyword(&Keyword::Flying));
    assert!(!effective.has_keyword(&Keyword::Vigilance));
}

#[test]
fn a_keyword_counter_outlasts_an_earlier_loss_of_all_abilities() {
    let mut state = two_player_game();
    let land = permanent(&mut state, land_with_vigilance());
    state
        .objects
        .get_mut(&land)
        .unwrap()
        .add_counters(CounterType::Flying, 1);
    state.continuous_effects.add_with_timestamp(
        effect(land, Layer::Ability, Modification::RemoveAbilities),
        BEFORE_EVERY_OBJECT,
    );

    let effective = state.effective_card(land).unwrap();

    // CR 613.7c: the counter is later than the effect, so it applies after
    // the abilities are removed.
    assert!(effective.has_keyword(&Keyword::Flying));
    assert!(!effective.has_keyword(&Keyword::Vigilance));
}

#[test]
fn a_keyword_counter_grants_its_keyword_outside_the_battlefield() {
    let mut state = two_player_game();
    let card = add_object(&mut state, ALICE, land_with_vigilance());
    state
        .objects
        .get_mut(&card)
        .unwrap()
        .add_counters(CounterType::Flying, 1);

    // CR 122.1b
    assert!(state
        .effective_card(card)
        .unwrap()
        .has_keyword(&Keyword::Flying));
}
