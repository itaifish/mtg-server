use super::tests_affinity_support::{cast_way, is_on_battlefield};
use super::tests_support::{
    add_mana, answer, cast, game, hand, in_graveyard, in_hand, object, permanent, resolve, ALICE,
};
use crate::engine::actions::cast_spell_with;
use crate::game::card::{CardType, ObjectId};
use crate::game::casting::{CastRequest, CastWay};
use crate::game::keyword::Keyword;
use crate::game::mana::ManaType;
use crate::game::state::{DecisionAnswer, GameState};

const BESTOW_FROM_HAND: CastWay = CastWay::Alternative(0);
const BESTOW_FROM_GRAVEYARD: CastWay = CastWay::Alternative(1);
const EVIDENCE_SIX: [&str; 2] = ["Seasoned Pyromancer", "Seasoned Pyromancer"];

fn evidence(state: &mut GameState) -> Vec<ObjectId> {
    EVIDENCE_SIX
        .iter()
        .map(|name| in_graveyard(state, ALICE, name))
        .collect()
}

fn choose_evidence(state: &mut GameState, cards: &[ObjectId]) {
    answer(
        state,
        ALICE,
        DecisionAnswer::Objects(cards.iter().copied().map(object).collect()),
    );
}

fn types(state: &GameState, object_id: ObjectId) -> Vec<CardType> {
    state.effective_card(object_id).unwrap().card_types
}

#[test]
fn the_phoenix_can_be_cast_for_its_normal_cost_as_a_creature() {
    let mut state = game();
    let phoenix = in_hand(&mut state, ALICE, "Detective's Phoenix");
    add_mana(&mut state, ALICE, ManaType::Red, 3);

    cast(&mut state, ALICE, phoenix, vec![]).unwrap();
    resolve(&mut state);

    assert!(is_on_battlefield(&state, phoenix));
    assert!(types(&state, phoenix).contains(&CardType::Creature));
    assert!(types(&state, phoenix).contains(&CardType::Enchantment));
    assert!(state.has_effective_keyword(phoenix, &Keyword::Flying));
    assert!(state.has_effective_keyword(phoenix, &Keyword::Haste));
}

// CR 702.103b, 303.4f: the bestow spell is an Aura that enters attached.
#[test]
fn the_phoenix_bestowed_on_a_creature_enchants_it() {
    let mut state = game();
    let phoenix = in_hand(&mut state, ALICE, "Detective's Phoenix");
    let evidence = evidence(&mut state);
    let bears = permanent(&mut state, ALICE, "Grizzly Bears");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    cast_way(
        &mut state,
        ALICE,
        phoenix,
        BESTOW_FROM_HAND,
        vec![object(bears)],
    );
    assert_eq!(
        state.pending_decision.as_ref().unwrap().prompt,
        "Choose the cards to exile for the cost"
    );
    choose_evidence(&mut state, &evidence);
    resolve(&mut state);

    assert!(is_on_battlefield(&state, phoenix));
    assert!(state.objects[&phoenix].is_bestowed());
    assert_eq!(
        state.objects[&phoenix]
            .attached_to
            .map(|attached| attached.object_id),
        Some(bears)
    );
    assert_eq!(
        types(&state, phoenix),
        vec![CardType::Enchantment],
        "a bestowed permanent is not a creature"
    );
    let card = state.effective_card(bears).unwrap();
    assert_eq!((card.power, card.toughness), (Some(4), Some(4)));
    assert!(card.has_keyword(&Keyword::Flying));
    assert!(card.has_keyword(&Keyword::Haste));
    assert!(evidence.iter().all(|card| state.exile.contains(card)));
}

// CR 702.103e: if the target is illegal as the spell resolves, the card
// becomes an enchantment creature instead of fizzling.
#[test]
fn the_bestowed_phoenix_becomes_a_creature_when_its_target_is_gone() {
    let mut state = game();
    let phoenix = in_hand(&mut state, ALICE, "Detective's Phoenix");
    let evidence = evidence(&mut state);
    let bears = permanent(&mut state, ALICE, "Grizzly Bears");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    cast_way(
        &mut state,
        ALICE,
        phoenix,
        BESTOW_FROM_HAND,
        vec![object(bears)],
    );
    choose_evidence(&mut state, &evidence);
    state.destroy(bears);
    resolve(&mut state);

    assert!(is_on_battlefield(&state, phoenix));
    assert!(!state.objects[&phoenix].is_bestowed());
    assert!(types(&state, phoenix).contains(&CardType::Creature));
}

// CR 702.103f
#[test]
fn the_bestowed_phoenix_becomes_a_creature_when_the_enchanted_creature_dies() {
    let mut state = game();
    let phoenix = in_hand(&mut state, ALICE, "Detective's Phoenix");
    let evidence = evidence(&mut state);
    let bears = permanent(&mut state, ALICE, "Grizzly Bears");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    cast_way(
        &mut state,
        ALICE,
        phoenix,
        BESTOW_FROM_HAND,
        vec![object(bears)],
    );
    choose_evidence(&mut state, &evidence);
    resolve(&mut state);
    assert!(state.objects[&phoenix].is_bestowed());

    state.destroy(bears);
    crate::engine::state_based::check(&mut state);

    assert!(is_on_battlefield(&state, phoenix));
    assert!(!state.objects[&phoenix].is_bestowed());
    assert!(types(&state, phoenix).contains(&CardType::Creature));
}

#[test]
fn the_phoenix_can_be_bestowed_from_the_graveyard() {
    let mut state = game();
    let phoenix = in_graveyard(&mut state, ALICE, "Detective's Phoenix");
    let evidence = evidence(&mut state);
    let bears = permanent(&mut state, ALICE, "Grizzly Bears");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: phoenix,
            targets: Some(vec![object(bears)]),
            way: Some(BESTOW_FROM_GRAVEYARD),
            cost_objects: Some(evidence.clone()),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(&mut state);

    assert!(is_on_battlefield(&state, phoenix));
    assert!(state.objects[&phoenix].is_bestowed());
}

#[test]
fn the_phoenix_cannot_be_cast_from_the_graveyard_for_its_normal_cost() {
    let mut state = game();
    let phoenix = in_graveyard(&mut state, ALICE, "Detective's Phoenix");
    add_mana(&mut state, ALICE, ManaType::Red, 3);

    assert!(cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: phoenix,
            targets: Some(vec![]),
            way: Some(CastWay::Normal),
            ..Default::default()
        },
    )
    .is_err());
}

#[test]
fn the_bestow_spell_needs_a_creature_target() {
    let mut state = game();
    let phoenix = in_hand(&mut state, ALICE, "Detective's Phoenix");
    let evidence = evidence(&mut state);
    let swamp = permanent(&mut state, ALICE, "Swamp");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    assert!(cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: phoenix,
            targets: Some(vec![object(swamp)]),
            way: Some(BESTOW_FROM_HAND),
            cost_objects: Some(evidence),
            ..Default::default()
        },
    )
    .is_err());
}

#[test]
fn the_bestow_cost_is_not_offered_without_evidence() {
    let mut state = game();
    let phoenix = in_hand(&mut state, ALICE, "Detective's Phoenix");
    in_graveyard(&mut state, ALICE, "Lightning Bolt");
    let bears = permanent(&mut state, ALICE, "Grizzly Bears");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    let result = cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: phoenix,
            targets: Some(vec![object(bears)]),
            way: Some(BESTOW_FROM_HAND),
            ..Default::default()
        },
    );

    assert!(result.is_err());
    assert_eq!(hand(&state, ALICE), vec![phoenix]);
    assert!(is_on_battlefield(&state, bears));
}
