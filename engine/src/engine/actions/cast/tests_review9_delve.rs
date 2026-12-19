use super::{cast_spell_with, INVALID_COST_OBJECTS, NOT_ENOUGH_MANA};
use crate::engine::actions::resolve_choice;
use crate::engine::actions::tests_support::{
    assert_illegal, creature, in_hand, main_phase_game, registered, ALICE,
};
use crate::engine::actions::ActionError;
use crate::game::card::{CardDefinition, ObjectId};
use crate::game::casting::{AlternativeCost, AlternativeCostKind, CastRequest, CastingRules};
use crate::game::effect::Value;
use crate::game::mana::{Color, ManaCost, ManaSymbol, ManaType, SymbolPayment};
use crate::game::stack::SpellTarget;
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};
use crate::game::zone::ZoneType;

const MURKTIDE: &str = "Murktide Regent";
/// Murktide Regent costs {5}{U}{U}.
const MURKTIDE_GENERIC: u32 = 5;
const MURKTIDE_BLUE: u32 = 2;
const FILLER: &str = "Lightning Bolt";
/// A delve creature that costs {4}{U}.
const DELVER_GENERIC: u32 = 4;
const REDUCTION: u32 = 3;
/// A game saved while delve was a list of alternative costs.
const OLDER_RULES: &str = r#"{"alternative_costs":[{"kind":"Delve","mana":{"symbols":[{"Generic":3},{"Colored":"Blue"},{"Colored":"Blue"}]},"from_zone":"Hand","components":[{"ExileOtherCardsFromGraveyard":2}]}]}"#;

fn graveyard_cards(state: &mut GameState, count: u32) -> Vec<ObjectId> {
    (0..count)
        .map(|_| {
            let card = in_hand(state, ALICE, registered(FILLER));
            state.move_object(card, ZoneType::Graveyard);
            card
        })
        .collect()
}

fn add_mana(state: &mut GameState, mana: ManaType, amount: u32) {
    state
        .get_player_mut(ALICE)
        .unwrap()
        .mana_pool
        .add(mana, amount);
}

fn pool_is_empty(state: &GameState) -> bool {
    state.get_player(ALICE).unwrap().mana_pool.is_empty()
}

fn cast_exiling(
    state: &mut GameState,
    spell: ObjectId,
    exiled: Option<Vec<ObjectId>>,
) -> Result<(), ActionError> {
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id: spell,
            targets: Some(vec![]),
            cost_objects: exiled,
            ..Default::default()
        },
    )
}

fn delver(generic_reduction: Option<Value>) -> CardDefinition {
    CardDefinition {
        mana_cost: Some(ManaCost {
            symbols: vec![
                ManaSymbol::Generic(DELVER_GENERIC),
                ManaSymbol::Colored(Color::Blue),
            ],
        }),
        casting: CastingRules {
            delve: true,
            generic_reduction,
            ..Default::default()
        },
        ..creature(2, 2)
    }
}

// CR 702.66a
#[test]
fn each_exiled_card_pays_for_one_generic_mana() {
    let mut state = main_phase_game();
    let murktide = in_hand(&mut state, ALICE, registered(MURKTIDE));
    let exiled = graveyard_cards(&mut state, 3);
    add_mana(&mut state, ManaType::Blue, MURKTIDE_BLUE);
    add_mana(&mut state, ManaType::Colorless, MURKTIDE_GENERIC - 3);

    cast_exiling(&mut state, murktide, Some(exiled.clone())).unwrap();

    assert_eq!(state.stack.len(), 1);
    assert!(exiled.iter().all(|card| state.exile.contains(card)));
    assert!(pool_is_empty(&state));
}

// CR 702.66a: delve pays for generic mana only.
#[test]
fn delve_pays_for_no_colored_mana() {
    let mut state = main_phase_game();
    let murktide = in_hand(&mut state, ALICE, registered(MURKTIDE));
    let exiled = graveyard_cards(&mut state, MURKTIDE_GENERIC + 1);
    add_mana(&mut state, ManaType::Blue, MURKTIDE_BLUE);

    assert_illegal(
        cast_exiling(&mut state, murktide, Some(exiled)),
        INVALID_COST_OBJECTS,
    );
}

#[test]
fn delve_exiles_only_other_cards_from_the_graveyard_of_the_caster() {
    let mut state = main_phase_game();
    let murktide = in_hand(&mut state, ALICE, registered(MURKTIDE));
    let in_hand_card = in_hand(&mut state, ALICE, registered(FILLER));
    add_mana(&mut state, ManaType::Blue, MURKTIDE_BLUE + MURKTIDE_GENERIC);

    assert_illegal(
        cast_exiling(&mut state, murktide, Some(vec![in_hand_card])),
        INVALID_COST_OBJECTS,
    );
}

#[test]
fn a_caster_with_cards_in_the_graveyard_is_asked_how_many_to_exile() {
    let mut state = main_phase_game();
    let murktide = in_hand(&mut state, ALICE, registered(MURKTIDE));
    let cards = graveyard_cards(&mut state, 2);
    add_mana(
        &mut state,
        ManaType::Blue,
        MURKTIDE_BLUE + MURKTIDE_GENERIC - 2,
    );

    cast_exiling(&mut state, murktide, None).unwrap();

    let decision = state.pending_decision.as_ref().unwrap();
    let DecisionKind::ChooseObjects {
        min, max, legal, ..
    } = &decision.kind
    else {
        panic!("expected a choice of cards, got {:?}", decision.kind);
    };
    assert_eq!((*min, *max), (0, 2));
    assert_eq!(legal.len(), 2);
    let answer = cards.iter().copied().map(SpellTarget::Object).collect();
    resolve_choice(&mut state, ALICE, DecisionAnswer::Objects(answer)).unwrap();
    assert_eq!(state.stack.len(), 1);
    assert!(cards.iter().all(|card| state.exile.contains(card)));
    assert!(pool_is_empty(&state));
}

#[test]
fn a_caster_may_exile_no_card() {
    let mut state = main_phase_game();
    let murktide = in_hand(&mut state, ALICE, registered(MURKTIDE));
    let cards = graveyard_cards(&mut state, 2);
    add_mana(&mut state, ManaType::Blue, MURKTIDE_BLUE + MURKTIDE_GENERIC);

    cast_exiling(&mut state, murktide, Some(vec![])).unwrap();

    assert_eq!(state.stack.len(), 1);
    assert!(cards.iter().all(|card| !state.exile.contains(card)));
    assert!(pool_is_empty(&state));
}

#[test]
fn a_caster_with_an_empty_graveyard_is_not_asked() {
    let mut state = main_phase_game();
    let murktide = in_hand(&mut state, ALICE, registered(MURKTIDE));
    add_mana(&mut state, ManaType::Blue, MURKTIDE_BLUE + MURKTIDE_GENERIC);

    cast_exiling(&mut state, murktide, None).unwrap();

    assert!(state.pending_decision.is_none());
    assert_eq!(state.stack.len(), 1);
}

#[test]
fn too_few_exiled_cards_leave_mana_to_pay() {
    let mut state = main_phase_game();
    let murktide = in_hand(&mut state, ALICE, registered(MURKTIDE));
    let exiled = graveyard_cards(&mut state, 2);
    add_mana(&mut state, ManaType::Blue, MURKTIDE_BLUE);

    assert_illegal(
        cast_exiling(&mut state, murktide, Some(exiled.clone())),
        NOT_ENOUGH_MANA,
    );
    assert!(exiled.iter().all(|card| !state.exile.contains(card)));
}

// CR 702.66b, 601.2f: delve counts the generic mana of the total cost,
// after the cost reductions.
#[test]
fn delve_pays_for_the_generic_mana_left_after_a_cost_reduction() {
    let mut state = main_phase_game();
    let reduced = delver(Some(Value::Constant(REDUCTION)));
    let spell = in_hand(&mut state, ALICE, reduced);
    let left = DELVER_GENERIC - REDUCTION;
    let too_many = graveyard_cards(&mut state, left + 1);
    add_mana(&mut state, ManaType::Blue, 1);

    assert_illegal(
        cast_exiling(&mut state, spell, Some(too_many.clone())),
        INVALID_COST_OBJECTS,
    );
    let enough = too_many[..left as usize].to_vec();
    cast_exiling(&mut state, spell, Some(enough)).unwrap();
    assert_eq!(state.stack.len(), 1);
    assert!(pool_is_empty(&state));
}

// CR 601.2h: a payment sent with the cast has one entry for each symbol of
// the cost that is left.
#[test]
fn a_payment_sent_with_the_cast_pays_what_delve_leaves() {
    let mut state = main_phase_game();
    let spell = in_hand(&mut state, ALICE, delver(None));
    let exiled = graveyard_cards(&mut state, DELVER_GENERIC - 1);
    add_mana(&mut state, ManaType::Blue, 2);
    let payment = vec![
        SymbolPayment {
            paid_with: vec![ManaType::Blue],
        },
        SymbolPayment {
            paid_with: vec![ManaType::Blue],
        },
    ];

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: spell,
            payment: Some(payment),
            targets: Some(vec![]),
            cost_objects: Some(exiled),
            ..Default::default()
        },
    )
    .unwrap();

    assert_eq!(state.stack.len(), 1);
    assert!(pool_is_empty(&state));
}

#[test]
fn a_spell_without_delve_takes_no_cards_for_its_cost() {
    let mut state = main_phase_game();
    let bear = in_hand(&mut state, ALICE, creature(2, 2));
    let cards = graveyard_cards(&mut state, 1);

    assert_illegal(
        cast_exiling(&mut state, bear, Some(cards)),
        INVALID_COST_OBJECTS,
    );
}

// CR 702.66b: delve is not an alternative cost.
#[test]
fn murktide_regent_has_delve_and_no_alternative_cost() {
    let murktide = registered(MURKTIDE);

    assert!(murktide.casting.delve);
    assert!(murktide.casting.alternative_costs.is_empty());
}

#[test]
fn rules_saved_with_delve_as_alternative_costs_load() {
    let rules: CastingRules = serde_json::from_str(OLDER_RULES).unwrap();

    assert!(!rules.delve);
    let [AlternativeCost { kind, .. }] = rules.alternative_costs.as_slice() else {
        panic!("expected one alternative cost");
    };
    assert_eq!(*kind, AlternativeCostKind::Delve);
}

#[test]
fn rules_without_delve_are_stored_without_the_field() {
    let stored = serde_json::to_value(CastingRules::default()).unwrap();

    assert!(stored.get("delve").is_none());
}
