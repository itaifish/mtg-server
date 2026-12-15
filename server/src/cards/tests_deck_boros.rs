use super::tests_support::{
    add_mana, answer, cast, game, graveyard, hand, in_graveyard, in_hand, in_library, life, object,
    permanent, player, power_toughness, resolve, tokens_named, ALICE, BOB,
};
use super::{card_by_name, deck_boros};
use crate::engine::actions::legality::ILLEGAL_TARGET;
use crate::engine::actions::{
    activate_ability, activate_mana_ability, cast_spell_with, ActionError,
};
use crate::game::card::{CardType, ObjectId};
use crate::game::casting::CastRequest;
use crate::game::counter::CounterType;
use crate::game::keyword::Keyword;
use crate::game::mana::{Color, ManaType, SymbolPayment};
use crate::game::stack::SpellTarget;
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};

const AVENGER_LOYALTY: u32 = 3;

const DECK_A_MAIN: [(&str, u32); 20] = [
    ("Ajani, Nacatl Pariah", 4),
    ("Arena of Glory", 3),
    ("Elegant Parlor", 2),
    ("Blood Moon", 1),
    ("Captain James T. Kirk", 3),
    ("Flooded Strand", 3),
    ("Galvanic Discharge", 4),
    ("Goblin Bombardment", 3),
    ("Guide of Souls", 4),
    ("Lightning Bolt", 2),
    ("Marsh Flats", 4),
    ("Ragavan, Nimble Pilferer", 4),
    ("Ocelot Pride", 4),
    ("Sacred Foundry", 3),
    ("Plains", 3),
    ("Seasoned Pyromancer", 3),
    ("Thraben Charm", 1),
    ("Voice of Victory", 4),
    ("Mountain", 1),
    ("Arid Mesa", 4),
];

const DECK_A_SIDEBOARD: [(&str, u32); 10] = [
    ("Blood Moon", 2),
    ("Sanctifier en-Vec", 2),
    ("Celestial Purge", 1),
    ("High Noon", 2),
    ("Obsidian Charmaw", 2),
    ("Prismatic Ending", 1),
    ("Rest in Peace", 1),
    ("Wrath of the Skies", 2),
    ("Wear // Tear", 1),
    ("Orim's Chant", 1),
];

#[test]
fn deck_a_list_is_sixty_cards_and_every_name_is_registered() {
    let main: u32 = DECK_A_MAIN.iter().map(|(_, count)| count).sum();
    let sideboard: u32 = DECK_A_SIDEBOARD.iter().map(|(_, count)| count).sum();
    assert_eq!(main, 60);
    assert_eq!(sideboard, 15);

    for (name, _) in DECK_A_MAIN.iter().chain(&DECK_A_SIDEBOARD) {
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
fn payment(symbols: &[&[ManaType]]) -> Vec<SymbolPayment> {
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

#[test]
fn goblin_bombardment_sacrifices_a_creature_to_deal_one_damage() {
    let mut state = game();
    let bombardment = permanent(&mut state, ALICE, "Goblin Bombardment");
    let lions = permanent(&mut state, ALICE, "Savannah Lions");

    activate_ability(&mut state, ALICE, bombardment, 0, vec![player(BOB)], &[]).unwrap();
    assert!(matches!(
        state.pending_decision.as_ref().unwrap().kind,
        DecisionKind::ChooseMode { .. }
    ));
    answer(&mut state, ALICE, DecisionAnswer::Modes(vec![0]));
    resolve(&mut state);

    assert_eq!(life(&state, BOB), 19);
    assert!(graveyard(&state, ALICE).contains(&lions));
    assert!(state.battlefield.contains(&bombardment));
}

#[test]
fn sanctifier_exiles_black_and_red_cards_from_every_graveyard() {
    let mut state = game();
    let sanctifier = in_hand(&mut state, ALICE, "Sanctifier en-Vec");
    let black_card = in_graveyard(&mut state, BOB, "Walking Corpse");
    let red_card = in_graveyard(&mut state, BOB, "Lightning Bolt");
    let white_card = in_graveyard(&mut state, BOB, "Plains");
    add_mana(&mut state, ALICE, ManaType::White, 2);

    cast(&mut state, ALICE, sanctifier, vec![]).unwrap();
    resolve(&mut state);
    resolve(&mut state);

    assert!(state.exile.contains(&black_card));
    assert!(state.exile.contains(&red_card));
    assert!(graveyard(&state, BOB).contains(&white_card));
}

#[test]
fn sanctifier_exiles_a_red_spell_instead_of_letting_it_reach_a_graveyard() {
    let mut state = game();
    permanent(&mut state, ALICE, "Sanctifier en-Vec");
    let bolt = in_hand(&mut state, ALICE, "Lightning Bolt");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    cast(&mut state, ALICE, bolt, vec![player(BOB)]).unwrap();
    resolve(&mut state);

    assert!(state.exile.contains(&bolt));
    assert!(!graveyard(&state, ALICE).contains(&bolt));
}

#[test]
fn sanctifier_cannot_be_targeted_by_a_red_spell() {
    let mut state = game();
    let sanctifier = permanent(&mut state, ALICE, "Sanctifier en-Vec");
    let bolt = in_hand(&mut state, ALICE, "Lightning Bolt");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    let result = cast(&mut state, ALICE, bolt, vec![object(sanctifier)]);

    assert!(matches!(result, Err(ActionError::Illegal(message)) if message == ILLEGAL_TARGET));
}

#[test]
fn wrath_of_the_skies_destroys_permanents_at_the_paid_energy_mana_value() {
    let mut state = game();
    let chalice = permanent(&mut state, BOB, "Chalice of the Void");
    let lions = permanent(&mut state, BOB, "Savannah Lions");
    let bombardment = permanent(&mut state, BOB, "Goblin Bombardment");
    let survivor = permanent(&mut state, BOB, "Seasoned Pyromancer");
    let wrath = in_hand(&mut state, ALICE, "Wrath of the Skies");
    add_mana(&mut state, ALICE, ManaType::White, 4);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: wrath,
            x: Some(2),
            targets: Some(vec![]),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(&mut state);
    assert_eq!(
        state.pending_decision.as_ref().unwrap().kind,
        DecisionKind::ChooseNumber { min: 0, max: 2 }
    );
    answer(&mut state, ALICE, DecisionAnswer::Number(2));

    let bob_graveyard = graveyard(&state, BOB);
    assert!(bob_graveyard.contains(&chalice));
    assert!(bob_graveyard.contains(&lions));
    assert!(bob_graveyard.contains(&bombardment));
    assert!(state.battlefield.contains(&survivor));
}

#[test]
fn wear_and_tear_can_be_fused_to_destroy_an_artifact_and_an_enchantment() {
    let mut state = game();
    let artifact = permanent(&mut state, BOB, "Chalice of the Void");
    let enchantment = permanent(&mut state, BOB, "Blood Moon");
    let wear_tear = in_hand(&mut state, ALICE, "Wear // Tear");
    add_mana(&mut state, ALICE, ManaType::Red, 2);
    add_mana(&mut state, ALICE, ManaType::White, 1);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: wear_tear,
            modes: Some(vec![2]),
            targets: Some(vec![object(artifact), object(enchantment)]),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(&mut state);

    let bob_graveyard = graveyard(&state, BOB);
    assert!(bob_graveyard.contains(&artifact));
    assert!(bob_graveyard.contains(&enchantment));
}

#[test]
fn tear_can_be_cast_on_its_own() {
    let mut state = game();
    let enchantment = permanent(&mut state, BOB, "Blood Moon");
    let wear_tear = in_hand(&mut state, ALICE, "Wear // Tear");
    add_mana(&mut state, ALICE, ManaType::White, 1);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: wear_tear,
            modes: Some(vec![1]),
            targets: Some(vec![object(enchantment)]),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(&mut state);

    assert!(graveyard(&state, BOB).contains(&enchantment));
}

#[test]
fn high_noon_sacrifices_itself_to_deal_five_damage() {
    let mut state = game();
    let high_noon = permanent(&mut state, ALICE, "High Noon");
    add_mana(&mut state, ALICE, ManaType::Red, 5);

    activate_ability(
        &mut state,
        ALICE,
        high_noon,
        0,
        vec![player(BOB)],
        &payment(&[
            &[ManaType::Red, ManaType::Red, ManaType::Red, ManaType::Red],
            &[ManaType::Red],
        ]),
    )
    .unwrap();
    resolve(&mut state);

    assert_eq!(life(&state, BOB), 15);
    assert!(graveyard(&state, ALICE).contains(&high_noon));
}

#[test]
fn ocelot_pride_copies_tokens_that_entered_this_turn_with_the_citys_blessing() {
    use super::tests_support::go_to_end_step;

    let mut state = game();
    permanent(&mut state, ALICE, "Ocelot Pride");
    let ajani = in_hand(&mut state, ALICE, "Ajani, Nacatl Pariah");
    add_mana(&mut state, ALICE, ManaType::White, 2);
    state.get_player_mut(ALICE).unwrap().city_blessing = true;

    cast(&mut state, ALICE, ajani, vec![]).unwrap();
    resolve(&mut state);
    resolve(&mut state);
    assert_eq!(tokens_named(&state, "Cat Warrior").len(), 1);
    state.gain_life(ALICE, 1);
    go_to_end_step(&mut state);
    resolve(&mut state);

    assert_eq!(tokens_named(&state, "Cat").len(), 2);
    assert_eq!(tokens_named(&state, "Cat Warrior").len(), 2);
}

#[test]
fn plains_and_mountain_tap_for_their_mana() {
    let mut state = game();
    let plains = permanent(&mut state, ALICE, "Plains");
    let mountain = permanent(&mut state, ALICE, "Mountain");

    activate_mana_ability(&mut state, ALICE, plains, 0).unwrap();
    activate_mana_ability(&mut state, ALICE, mountain, 0).unwrap();

    let pool = &state.get_player(ALICE).unwrap().mana_pool;
    assert_eq!(pool.white.unrestricted, 1);
    assert_eq!(pool.red.unrestricted, 1);
}

#[test]
fn fetch_lands_find_a_land_with_the_right_basic_type() {
    for land in ["Arid Mesa", "Marsh Flats", "Flooded Strand"] {
        let mut state = game();
        let fetch = permanent(&mut state, ALICE, land);
        let library = in_library(&mut state, ALICE, &["Forest", "Plains"]);
        let plains = library[1];

        activate_ability(&mut state, ALICE, fetch, 0, vec![], &[]).unwrap();
        resolve(&mut state);
        answer(&mut state, ALICE, DecisionAnswer::Modes(vec![0]));

        assert!(state.battlefield.contains(&plains), "{land}");
        assert!(!state.player_zones[ALICE].library.contains(&plains));
    }
}

#[test]
fn lightning_bolt_deals_three_damage_to_a_player() {
    let mut state = game();
    let bolt = in_hand(&mut state, ALICE, "Lightning Bolt");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    cast(&mut state, ALICE, bolt, vec![player(BOB)]).unwrap();
    resolve(&mut state);

    assert_eq!(life(&state, BOB), 17);
}

#[test]
fn sanctifier_protection_includes_both_colors() {
    let mut state = game();
    let sanctifier = permanent(&mut state, ALICE, "Sanctifier en-Vec");
    let keywords = &state.objects[&sanctifier].definition.keywords;

    assert!(keywords.contains_key(&Keyword::Protection("black".into())));
    assert!(keywords.contains_key(&Keyword::Protection("red".into())));
}
