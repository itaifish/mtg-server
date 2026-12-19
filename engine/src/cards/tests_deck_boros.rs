use super::tests_decklists::{BOROS_MAIN, BOROS_SIDEBOARD};
use super::tests_support::{
    add_mana, answer, cast, game, graveyard, hand, in_graveyard, in_hand, in_library, life, object,
    permanent, player, power_toughness, resolve, tokens_named, ALICE, BOB,
};
use super::{card_by_name, deck_boros};
use crate::engine::actions::activate_ability;
use crate::game::card::{CardType, ObjectId};
use crate::game::counter::CounterType;
use crate::game::mana::{Color, ManaType, SymbolPayment};
use crate::game::stack::SpellTarget;
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};

const AVENGER_LOYALTY: u32 = 3;

#[test]
fn deck_a_list_is_sixty_cards_and_every_name_is_registered() {
    let main: u32 = BOROS_MAIN.iter().map(|(_, count)| count).sum();
    let sideboard: u32 = BOROS_SIDEBOARD.iter().map(|(_, count)| count).sum();
    assert_eq!(main, 60);
    assert_eq!(sideboard, 15);

    for (name, _) in BOROS_MAIN.iter().chain(BOROS_SIDEBOARD.iter()) {
        let definition = card_by_name(name).unwrap_or_else(|| panic!("{name} is not registered"));
        assert_eq!(definition.name, *name);
    }
}

#[test]
fn deck_boros_set_contains_every_new_boros_card() {
    let names: Vec<String> = deck_boros::cards()
        .into_iter()
        .map(|card| card.name)
        .collect();
    for name in [
        "Ajani, Nacatl Pariah",
        "Seasoned Pyromancer",
        "Goblin Bombardment",
        "Sanctifier en-Vec",
        "Wrath of the Skies",
        "Wear // Tear",
    ] {
        assert!(names.iter().any(|candidate| candidate == name));
    }
}

/// One payment per mana symbol. Each entry lists the mana that pays one
/// symbol, so a generic symbol is paid with several.
pub(super) fn payment(symbols: &[&[ManaType]]) -> Vec<SymbolPayment> {
    symbols
        .iter()
        .map(|paid_with| SymbolPayment {
            paid_with: paid_with.to_vec(),
        })
        .collect()
}

/// Puts Ajani on the battlefield with two Cats, kills one, and chooses to
/// exile and return Ajani transformed. Returns Ajani and the surviving Cat.
fn transformed_ajani(state: &mut GameState) -> (ObjectId, ObjectId) {
    let ajani = permanent(state, ALICE, "Ajani, Nacatl Pariah");
    let doomed = in_hand(state, ALICE, "Savannah Lions");
    let survivor = in_hand(state, ALICE, "Savannah Lions");
    add_mana(state, ALICE, ManaType::White, 2);
    cast(state, ALICE, doomed, vec![]).unwrap();
    resolve(state);
    cast(state, ALICE, survivor, vec![]).unwrap();
    resolve(state);

    let bolt = in_hand(state, ALICE, "Lightning Bolt");
    add_mana(state, ALICE, ManaType::Red, 1);
    cast(state, ALICE, bolt, vec![object(doomed)]).unwrap();
    resolve(state);
    resolve(state);
    assert_eq!(
        state.pending_decision.as_ref().unwrap().kind,
        DecisionKind::YesNo
    );
    answer(state, ALICE, DecisionAnswer::YesNo(true));

    assert_eq!(
        state.objects[&ajani].definition.name,
        "Ajani, Nacatl Avenger"
    );
    assert_eq!(state.objects[&ajani].loyalty_counters, 3);
    assert_eq!(
        state.objects[&ajani].definition.card_types,
        vec![CardType::Planeswalker]
    );
    (ajani, survivor)
}

#[test]
fn ajani_enters_with_a_cat_warrior_token() {
    let mut state = game();
    let ajani = in_hand(&mut state, ALICE, "Ajani, Nacatl Pariah");
    add_mana(&mut state, ALICE, ManaType::White, 2);

    cast(&mut state, ALICE, ajani, vec![]).unwrap();
    resolve(&mut state);
    resolve(&mut state);

    let tokens = tokens_named(&state, "Cat Warrior");
    assert_eq!(tokens.len(), 1);
    assert_eq!(power_toughness(&state, tokens[0]), (2, 1));
    assert!(state.objects[&tokens[0]]
        .definition
        .colors
        .contains(&Color::White));
}

#[test]
fn ajani_transforms_when_another_cat_dies_and_his_plus_two_pumps_cats() {
    let mut state = game();
    let (ajani, survivor) = transformed_ajani(&mut state);

    activate_ability(&mut state, ALICE, ajani, 0, vec![], &[]).unwrap();
    resolve(&mut state);

    assert_eq!(
        state.objects[&survivor].counter_count(&CounterType::plus_one_plus_one()),
        1
    );
    assert_eq!(power_toughness(&state, survivor), (3, 2));
}

#[test]
fn ajanis_zero_makes_a_cat_and_reflexively_damages_a_player() {
    let mut state = game();
    let (ajani, _survivor) = transformed_ajani(&mut state);
    permanent(&mut state, ALICE, "Goblin Bombardment");

    activate_ability(&mut state, ALICE, ajani, 1, vec![], &[]).unwrap();
    resolve(&mut state);

    let decision = state
        .pending_decision
        .as_ref()
        .expect("the reflexive damage target");
    assert!(matches!(decision.kind, DecisionKind::ChooseObjects { .. }));
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![player(BOB)]),
    );
    resolve(&mut state);

    assert_eq!(life(&state, BOB), 18);
}

#[test]
fn ajanis_zero_does_not_damage_without_another_red_permanent() {
    let mut state = game();
    let (ajani, _survivor) = transformed_ajani(&mut state);

    activate_ability(&mut state, ALICE, ajani, 1, vec![], &[]).unwrap();
    resolve(&mut state);
    resolve(&mut state);

    assert_eq!(life(&state, BOB), 20);
}

#[test]
fn ajanis_minus_four_keeps_one_of_each_type_and_sacrifices_the_rest() {
    let mut state = game();
    let ajani = permanent(&mut state, ALICE, "Ajani, Nacatl Pariah");
    state.objects.get_mut(&ajani).unwrap().transform();
    state.objects.get_mut(&ajani).unwrap().loyalty_counters = 5;

    for name in [
        "Chalice of the Void",
        "Chalice of the Void",
        "Savannah Lions",
        "Savannah Lions",
        "Goblin Bombardment",
        "Goblin Bombardment",
    ] {
        permanent(&mut state, BOB, name);
    }
    let bob_walker = permanent(&mut state, BOB, "Ajani, Nacatl Pariah");
    let walker = state.objects.get_mut(&bob_walker).unwrap();
    walker.transform();
    walker.loyalty_counters = AVENGER_LOYALTY;

    activate_ability(&mut state, ALICE, ajani, 2, vec![], &[]).unwrap();
    resolve(&mut state);

    let mut kept = vec![];
    for _ in 0..4 {
        let decision = state.pending_decision.clone().expect("a type to keep");
        let target = match decision.kind {
            DecisionKind::ChooseObjects { legal, .. } => legal[0].clone(),
            other => panic!("expected an object choice, got {other:?}"),
        };
        let object_id = match target {
            SpellTarget::Object(object_id) => object_id,
            SpellTarget::Player(_) => panic!("expected a permanent"),
        };
        kept.push(object_id);
        answer(
            &mut state,
            BOB,
            DecisionAnswer::Objects(vec![object(object_id)]),
        );
    }

    assert_eq!(kept.len(), 4);
    for object_id in &kept {
        assert!(state.battlefield.contains(object_id));
    }
    let bob_nonlands: Vec<ObjectId> = state
        .battlefield
        .iter()
        .copied()
        .filter(|object_id| {
            state.objects[object_id].controller() == BOB
                && !state.objects[object_id]
                    .definition
                    .card_types
                    .contains(&CardType::Land)
        })
        .collect();
    assert_eq!(bob_nonlands.len(), 4);
}

#[test]
fn seasoned_pyromancer_discards_draws_and_makes_tokens_for_nonlands() {
    let mut state = game();
    let pyromancer = in_hand(&mut state, ALICE, "Seasoned Pyromancer");
    let bolt = in_hand(&mut state, ALICE, "Lightning Bolt");
    let discharge = in_hand(&mut state, ALICE, "Galvanic Discharge");
    in_hand(&mut state, ALICE, "Mountain");
    in_hand(&mut state, ALICE, "Plains");
    in_library(
        &mut state,
        ALICE,
        &["Mountain", "Plains", "Mountain", "Plains"],
    );
    add_mana(&mut state, ALICE, ManaType::Red, 3);

    cast(&mut state, ALICE, pyromancer, vec![]).unwrap();
    resolve(&mut state);
    resolve(&mut state);

    let decision = state.pending_decision.as_ref().expect("the discard choice");
    assert!(matches!(
        decision.kind,
        DecisionKind::ChooseObjects { min: 2, max: 2, .. }
    ));
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(bolt), object(discharge)]),
    );

    assert!(graveyard(&state, ALICE).contains(&bolt));
    assert!(graveyard(&state, ALICE).contains(&discharge));
    assert_eq!(tokens_named(&state, "Elemental").len(), 2);
    assert_eq!(hand(&state, ALICE).len(), 4);
}

#[test]
fn seasoned_pyromancer_exiles_itself_from_the_graveyard_for_two_tokens() {
    let mut state = game();
    let pyromancer = in_graveyard(&mut state, ALICE, "Seasoned Pyromancer");
    add_mana(&mut state, ALICE, ManaType::Red, 5);

    activate_ability(
        &mut state,
        ALICE,
        pyromancer,
        0,
        vec![],
        &payment(&[
            &[ManaType::Red, ManaType::Red, ManaType::Red],
            &[ManaType::Red],
            &[ManaType::Red],
        ]),
    )
    .unwrap();
    resolve(&mut state);

    assert!(state.exile.contains(&pyromancer));
    assert_eq!(tokens_named(&state, "Elemental").len(), 2);
}
