use std::collections::HashMap;

use crate::game::ability::{StaticAbility, ISLAND, MOUNTAIN, PLAINS};
use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::continuous::{
    AffectedSelector, Layer, Modification, StaticCondition, StaticContinuous,
};
use crate::game::effect::{ControllerFilter, Selector};
use crate::game::stack::StackEntry;
use crate::game::state::tests_helper::{add_object, two_player_game};
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

const ALICE: &str = "alice";
const BOB: &str = "bob";
const PRINTED: (i32, i32) = (0, 0);
const FIXED_SIZE: i32 = 5;
const TOUGHNESS_BONUS: i32 = 1;
/// Alice's lands have two basic land types between them.
const ALICE_DOMAIN: (i32, i32) = (2, 2);
/// A creature card and a land card are two card types, and the toughness
/// is one more.
const TWO_TYPES_IN_GRAVEYARD: (i32, i32) = (2, 3);

fn land(types: &[&str]) -> CardDefinition {
    CardDefinition {
        name: "Test Land".into(),
        card_types: vec![CardType::Land],
        subtypes: types.iter().map(|land_type| (*land_type).into()).collect(),
        ..Default::default()
    }
}

fn creature_with(ability: StaticContinuous) -> CardDefinition {
    let mut definition = CardDefinition {
        name: "Test Creature".into(),
        card_types: vec![CardType::Creature],
        power: Some(PRINTED.0),
        toughness: Some(PRINTED.1),
        ..Default::default()
    };
    definition.abilities.static_abilities =
        HashMap::from([(ZoneType::Battlefield, vec![StaticAbility::from(ability)])]);
    definition
}

fn defines_size(modification: Modification) -> StaticContinuous {
    StaticContinuous {
        layer: Layer::PowerToughnessA,
        affected: AffectedSelector::Source,
        modification,
        condition: None,
    }
}

/// A creature whose power and toughness are its controller's domain count.
fn domain_creature() -> CardDefinition {
    creature_with(defines_size(Modification::SetPTToDomain))
}

/// Alice controls a Plains and an Island, and Bob controls a Mountain.
fn game_with_lands() -> GameState {
    let mut state = two_player_game();
    for (owner, land_type) in [(ALICE, PLAINS), (ALICE, ISLAND), (BOB, MOUNTAIN)] {
        let id = add_object(&mut state, owner, land(&[land_type]));
        state.battlefield.insert(id);
    }
    state
}

fn in_hand(state: &mut GameState, owner: &str, definition: CardDefinition) -> ObjectId {
    let id = add_object(state, owner, definition);
    state.player_zones.get_mut(owner).unwrap().hand.insert(id);
    id
}

fn in_graveyard(state: &mut GameState, owner: &str, definition: CardDefinition) -> ObjectId {
    let id = add_object(state, owner, definition);
    state
        .player_zones
        .get_mut(owner)
        .unwrap()
        .graveyard
        .push(id);
    id
}

fn size(state: &GameState, id: ObjectId) -> (i32, i32) {
    let card = state.effective_card(id).unwrap();
    (card.power.unwrap(), card.toughness.unwrap())
}

// CR 604.3, 108.4a: the ability works in the hand, and "you" is the owner
// of a card that has no controller.
#[test]
fn a_characteristic_defining_ability_sets_the_size_of_a_card_in_a_hand() {
    let mut state = game_with_lands();
    let card = in_hand(&mut state, ALICE, domain_creature());

    assert_eq!(size(&state, card), ALICE_DOMAIN);
}

// CR 604.3
#[test]
fn a_characteristic_defining_ability_sets_the_size_of_a_card_in_a_graveyard() {
    let mut state = game_with_lands();
    let card = in_graveyard(&mut state, ALICE, domain_creature());

    assert_eq!(size(&state, card), ALICE_DOMAIN);
}

// CR 604.3
#[test]
fn a_characteristic_defining_ability_sets_the_size_of_a_card_in_exile() {
    let mut state = game_with_lands();
    let permanents_you_control = Modification::SetPTToCount(Selector::Permanents {
        controller: ControllerFilter::You,
        filters: vec![],
    });
    let card = add_object(
        &mut state,
        ALICE,
        creature_with(defines_size(permanents_you_control)),
    );
    state.exile.insert(card);

    assert_eq!(size(&state, card), ALICE_DOMAIN);
}

// CR 604.3, 112.2: a spell is controlled by the player who cast it, so the
// ability counts that player's lands and not the lands of the card's owner.
#[test]
fn a_characteristic_defining_ability_sets_the_size_of_a_spell_for_its_controller() {
    let mut state = game_with_lands();
    let spell = add_object(&mut state, BOB, domain_creature());
    state.objects.get_mut(&spell).unwrap().controller = Some(ALICE.into());
    state.stack.push(StackEntry::spell(spell, ALICE, vec![], 0));

    assert_eq!(size(&state, spell), ALICE_DOMAIN);
}

// CR 604.3: the card counts itself among the cards in its graveyard.
#[test]
fn a_card_in_a_graveyard_counts_the_card_types_in_that_graveyard() {
    let mut state = two_player_game();
    in_graveyard(&mut state, ALICE, land(&[]));
    let by_card_types = Modification::SetPTToCardTypesInGraveyard {
        toughness_bonus: TOUGHNESS_BONUS,
    };
    let card = in_graveyard(
        &mut state,
        ALICE,
        creature_with(defines_size(by_card_types)),
    );

    assert_eq!(size(&state, card), TWO_TYPES_IN_GRAVEYARD);
}

// CR 614.12: an effect that changes how the permanent enters reads the
// size the ability gives it.
#[test]
fn a_characteristic_defining_ability_sets_the_size_of_a_permanent_as_it_enters() {
    let mut state = game_with_lands();
    let card = in_hand(&mut state, ALICE, domain_creature());

    let entering = state.effective_card_as_entering(card).unwrap();

    assert_eq!(
        (entering.power.unwrap(), entering.toughness.unwrap()),
        ALICE_DOMAIN
    );
}

// CR 604.3a: an ability with a condition is not characteristic-defining.
#[test]
fn a_conditional_ability_does_not_work_outside_the_battlefield() {
    let mut state = game_with_lands();
    let conditional = StaticContinuous {
        condition: Some(StaticCondition::DuringYourTurn),
        ..defines_size(Modification::SetPTToDomain)
    };
    let card = in_hand(&mut state, ALICE, creature_with(conditional));

    assert_eq!(size(&state, card), PRINTED);
}

// CR 604.3a, 613.4b: an ability that sets a fixed power and toughness is
// not characteristic-defining.
#[test]
fn an_ability_of_another_layer_does_not_work_outside_the_battlefield() {
    let mut state = game_with_lands();
    let fixed = StaticContinuous {
        layer: Layer::PowerToughnessB,
        ..defines_size(Modification::SetPT {
            power: FIXED_SIZE,
            toughness: FIXED_SIZE,
        })
    };
    let card = in_hand(&mut state, ALICE, creature_with(fixed));

    assert_eq!(size(&state, card), PRINTED);
}

// CR 613.4a: on the battlefield the ability applies with the static
// abilities of every permanent.
#[test]
fn a_characteristic_defining_ability_applies_once_on_the_battlefield() {
    let mut state = game_with_lands();
    let card = add_object(&mut state, ALICE, domain_creature());
    state.battlefield.insert(card);

    assert_eq!(size(&state, card), ALICE_DOMAIN);
}
